// Linux x86-64, Node-API. SIMD_ONLY compiles without any CUDA symbols.
// The driver consumes PTX directly, so the machine does not need a CUDA toolkit.
#include <node_api.h>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <string>
#include <emmintrin.h>

#ifndef SIMD_ONLY
using Address = uint64_t;
struct CUctx_st; struct CUmod_st; struct CUfunc_st; struct CUstream_st;
extern "C" {
int cuInit(unsigned);
int cuDeviceGetCount(int*);
int cuDeviceGetName(char*, int, int);
int cuCtxCreate_v2(CUctx_st**, unsigned, int);
int cuCtxDestroy_v2(CUctx_st*);
int cuCtxSetCurrent(CUctx_st*);
int cuModuleLoadData(CUmod_st**, const void*);
int cuModuleGetFunction(CUfunc_st**, CUmod_st*, const char*);
int cuMemAlloc_v2(Address*, size_t);
int cuMemcpyHtoD_v2(Address, const void*, size_t);
int cuMemcpyDtoH_v2(void*, Address, size_t);
int cuLaunchKernel(CUfunc_st*, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned,
                   unsigned, CUstream_st*, void**, void**);
}

static const char kernel[] = R"ptx(
.version 7.1
.target sm_86
.address_size 64
.visible .entry pixels(.param .u64 a, .param .u64 b, .param .u64 result, .param .u32 n) {
    .reg .pred p;
    .reg .b32 r<14>;
    .reg .b64 q<7>;
    ld.param.u64 q0,[a]; ld.param.u64 q1,[b]; ld.param.u64 q2,[result];
    ld.param.u32 r0,[n];
    mov.u32 r1,%ctaid.x; mov.u32 r2,%ntid.x; mov.u32 r3,%tid.x;
    mad.lo.u32 r4,r1,r2,r3;
    setp.ge.u32 p,r4,r0; @p ret;
    mul.wide.u32 q3,r4,4;
    add.u64 q4,q0,q3; add.u64 q5,q1,q3;
    ld.global.u32 r5,[q4]; ld.global.u32 r6,[q5];
    mov.u32 r7,0; mov.u32 r8,0;
channel:
    and.b32 r9,r5,255; and.b32 r10,r6,255;
    sub.s32 r11,r9,r10; abs.s32 r12,r11; max.u32 r7,r7,r12;
    shr.u32 r5,r5,8; shr.u32 r6,r6,8;
    add.u32 r8,r8,1; setp.lt.u32 p,r8,4; @p bra channel;
    cvt.u64.u32 q3,r4; add.u64 q6,q2,q3; st.global.u8 [q6],r7; ret;
}
)ptx";

static void check(int status) {
    if (status) throw std::runtime_error("CUDA driver error " + std::to_string(status));
}

struct Card {
    CUctx_st* context = nullptr;
    CUfunc_st* fn = nullptr;
    Address a{}, b{}, result{};
    static constexpr unsigned batch = 1u << 22;
    ~Card() { if (context) cuCtxDestroy_v2(context); }
    void start() {
        int count = 0, index = -1;
        check(cuInit(0));
        check(cuDeviceGetCount(&count));
        for (int i = 0; i < count; ++i) {
            char name[256] = {};
            check(cuDeviceGetName(name, sizeof name, i));
            if (std::string(name) == "NVIDIA GeForce RTX 3090") {
                index = i;
                std::fprintf(stderr, "CUDA device %d: %s\n", i, name);
                break;
            }
        }
        if (index < 0) throw std::runtime_error("RTX 3090 unavailable");
        check(cuCtxCreate_v2(&context, 0, index));
        CUmod_st* module;
        check(cuModuleLoadData(&module, kernel));
        check(cuModuleGetFunction(&fn, module, "pixels"));
        check(cuMemAlloc_v2(&a, batch*4));
        check(cuMemAlloc_v2(&b, batch*4));
        check(cuMemAlloc_v2(&result, batch));
    }
    void compare(const uint8_t* left, const uint8_t* right, uint8_t* out, size_t pixels) {
        check(cuCtxSetCurrent(context));
        for (size_t i = 0; i < pixels; i += batch) {
            unsigned n = std::min<size_t>(batch, pixels-i);
            check(cuMemcpyHtoD_v2(a, left+4*i, 4*n));
            check(cuMemcpyHtoD_v2(b, right+4*i, 4*n));
            void* args[] = {&a,&b,&result,&n};
            check(cuLaunchKernel(fn, (n+127)/128, 1, 1, 128, 1, 1, 0, nullptr, args, nullptr));
            check(cuMemcpyDtoH_v2(out+i, result, n));
        }
    }
};

#endif

// SIMD reference. Saturating subtraction in both directions gives unsigned absolute differences.
static void reference(const uint8_t* a, const uint8_t* b, uint8_t* out, size_t n) {
    size_t i = 0;
    for (; i + 4 <= n; i += 4) {
        auto x = _mm_loadu_si128(reinterpret_cast<const __m128i*>(a+4*i));
        auto y = _mm_loadu_si128(reinterpret_cast<const __m128i*>(b+4*i));
        auto d = _mm_or_si128(_mm_subs_epu8(x,y), _mm_subs_epu8(y,x));
        d = _mm_max_epu8(d, _mm_srli_epi32(d, 8));
        d = _mm_max_epu8(d, _mm_srli_epi32(d, 16));
        d = _mm_and_si128(d, _mm_set1_epi32(255));
        d = _mm_packs_epi32(d,d);
        int four = _mm_cvtsi128_si32(_mm_packus_epi16(d,d));
        std::memcpy(out+i, &four, 4);
    }
    for (; i < n; ++i) {
        int most = 0;
        for (int c = 0; c < 4; ++c) most = std::max(most, std::abs(int(a[4*i+c])-b[4*i+c]));
        out[i] = most;
    }
}

static napi_value compare(napi_env env, napi_callback_info info) {
    size_t argc = 2, n = 0, other = 0;
    napi_value args[2], buffer;
    void *a, *b, *out, *data;
    if (napi_get_cb_info(env, info, &argc, args, nullptr, &data) != napi_ok || argc != 2 ||
        napi_get_buffer_info(env, args[0], &a, &n) != napi_ok ||
        napi_get_buffer_info(env, args[1], &b, &other) != napi_ok || n != other || n % 4 ||
        napi_create_buffer(env, n/4, &out, &buffer) != napi_ok) {
        napi_throw_error(env, nullptr, "expected two equal RGBA buffers");
        return nullptr;
    }
    try {
#ifndef SIMD_ONLY
        if (data) static_cast<Card*>(data)->compare(static_cast<uint8_t*>(a), static_cast<uint8_t*>(b), static_cast<uint8_t*>(out), n/4);
        else
#endif
        reference(static_cast<uint8_t*>(a), static_cast<uint8_t*>(b), static_cast<uint8_t*>(out), n/4);
        return buffer;
    } catch (const std::exception& e) { napi_throw_error(env, nullptr, e.what()); return nullptr; }
}

NAPI_MODULE_INIT() {
#ifndef SIMD_ONLY
    auto card = new Card();
    try { card->start(); }
    catch (const std::exception& e) { delete card; napi_throw_error(env, nullptr, e.what()); return nullptr; }
    napi_add_env_cleanup_hook(env, [](void* data){ delete static_cast<Card*>(data); }, card);
#endif
    napi_property_descriptor methods[] = {
#ifndef SIMD_ONLY
        {"cuda", nullptr, compare, nullptr, nullptr, nullptr, napi_default, card},
#endif
        {"reference", nullptr, compare, nullptr, nullptr, nullptr, napi_default, nullptr}
    };
    napi_define_properties(env, exports, sizeof(methods)/sizeof(methods[0]), methods);
    return exports;
}
