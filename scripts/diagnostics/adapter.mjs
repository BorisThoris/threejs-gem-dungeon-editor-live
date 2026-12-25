// The probe page must have a trustworthy origin for navigator.gpu, and no game code.
export async function preflight(context, origin, backend, gpu) {
  const page=await context.newPage();
  try {
    await page.route(origin+'/__probe',route=>route.fulfill({contentType:'text/html',body:'<!doctype html>'}));
    await page.goto(origin+'/__probe');
    const chosen=await page.evaluate(async backend=>{
      if (backend!=='webgl') {
        const a=await navigator.gpu?.requestAdapter({powerPreference:'high-performance'});
        if (a || backend==='webgpu') return {api:'webgpu',name:a?.info?.description||'',fallback:a?.info?.isFallbackAdapter};
      }
      const gl=document.createElement('canvas').getContext('webgl2');
      const ext=gl?.getExtension('WEBGL_debug_renderer_info');
      return {api:'webgl',name:ext?gl.getParameter(ext.UNMASKED_RENDERER_WEBGL):''};
    },backend);
    console.log('GPU preflight',chosen);
    if (!chosen.name || chosen.fallback || /swiftshader|llvmpipe|softpipe|lavapipe|warp|basic render|swrast/i.test(chosen.name) ||
        (gpu && !chosen.name.includes(gpu))) throw Error('unverified '+chosen.api+' adapter: nothing measured');
    return chosen;
  } finally { await page.close(); }
}
