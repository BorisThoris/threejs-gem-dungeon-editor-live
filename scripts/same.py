#!/usr/bin/env python3
"""Puts the sines, angles and powers that are the same on every machine (crates/matter/src/same.rs) in the place of the machine's own.

  python3 scripts/same.py            changes crates/matter/src and crates/core/src
  python3 scripts/same.py --check    changes nothing; says what it would, and ends with 1 if there is anything

It can be run again on any later state and on any branch: what is done already it leaves alone. After a merge, run it once more.
Words in comments and in strings stay as they are.

`max` and `min` go as well (which of 0 and -0 they leave is up to the machine), but for those with a whole number written after them; so does
`total_cmp` (what is no number has a sign, and that is up to the processor). `sort_unstable_by` becomes `sort_by`: among equals the first
leaves an order that hangs on how large the things are, and `usize` is half as large in a browser. `sort_unstable` itself may stay: it asks
for a whole order, and there equals are the same thing. A `HashMap` becomes a `Found` and a `HashSet` a `Seen`, which nobody can go
through: where somebody did, it no longer compiles, and wants a `BTreeMap`. What this cannot mend it names, and ends with 1.
"""
import pathlib, re, sys

NAMES = {'sin': 'sine', 'cos': 'cosine', 'sin_cos': 'sine_cosine', 'tan': 'tangent', 'asin': 'arcsine', 'acos': 'arccosine', 'atan': 'arctangent', 'atan2': 'arctangent2',
         'hypot': 'hypotenuse', 'cbrt': 'cube_root', 'exp': 'exponential', 'log2': 'logarithm2', 'ln': 'logarithm', 'powf': 'power_of', 'powi': 'raised', 'total_cmp': 'against'}
ALIKE = {'max': 'larger', 'min': 'smaller'}
STABLE = {'sort_unstable_by': 'sort_by', 'sort_unstable_by_key': 'sort_by_key'}
ALL = {**NAMES, **ALIKE, **STABLE}
# Nobody has needed these yet. Whoever does writes them in same.rs first and adds a word above.
MISSING = ['exp2', 'exp_m1', 'ln_1p', 'log', 'log10', 'sinh', 'cosh', 'tanh', 'asinh', 'acosh', 'atanh', 'mul_add', 'gamma', 'ln_gamma']
# These ask what time it is, how many cores there are, how wide a number is: nothing a rule may know.
ASKS = re.compile(r'\b(?:Instant|SystemTime|RandomState|available_parallelism|(?:to|from)_ne_bytes)\b')
CALL = re.compile(r'(?:(?<=\.)|(?<=f32::)|(?<=f64::)|(?<=f32>::)|(?<=f64>::))(' + '|'.join([*ALL, *MISSING]) + r')\b(?!\s*:)')
# The tests at the end of a file.
TESTS = re.compile(r'^#\[cfg\(test\)\]\s*mod \w+ \{\n(?=( +))', re.M)
# A comment, a string or a character, whichever begins first.
QUIET = re.compile(r'//[^\n]*|/\*.*?\*/|b?r(#*)".*?"\1|b?"(?:\\.|[^"\\])*"|\'(?:\\.[^\']*|[^\\\'])\'', re.S)

def spoken(text):
    """The pieces of a file that are code, and those that are not."""
    at = 0
    for m in QUIET.finditer(text):
        yield True, text[at:m.start()]
        yield False, m.group()
        at = m.end()
    yield True, text[at:]

HASHED = {'Map': 'Found', 'Set': 'Seen'}
def found(text, own):
    """Without what has another order every time, but for the tests at the end: they may count with it, and nothing of it gets into a world."""
    n = 0
    def put(m):
        nonlocal n
        n += 1
        return own + '::same::' + HASHED[m.group(1)] if m.group().startswith('std') else HASHED[m.group(1)]
    t = TESTS.search(text)
    end = t.start() if t else len(text)
    if re.search(r'std::collections::\{[^}]*\bHash', ''.join(s for c, s in spoken(text[:end]) if c)): return text, 0
    top = ''.join(re.sub(r'\b(?:std::collections::)?Hash(Map|Set)\b', put, s) if c else s for c, s in spoken(text[:end]))
    return top + text[end:], n

def changed(text, path):
    lacks = []
    text, n = found(text, 'crate' if '/matter/' in path.as_posix() else 'gem_matter')
    def name(m):
        nonlocal n
        # A field or a word of the same name is not called, and a path like `f32::sin` is handed on.
        rest = m.string[m.end():]
        if m.string[:m.start()].endswith('.') and not re.match(r'\s*(::<[^>]*>)?\s*\(', rest): return m.group()
        if m.group(1) in MISSING: lacks.append(m.group(1)); return m.group()
        # `iter.max()` asks for no other, and after a whole number stands a whole number.
        if m.group(1) in ALIKE and re.match(r'\(\s*(\)|-?[0-9][0-9_]*([ui](8|16|32|64|size))?\s*\))', rest): return m.group()
        n += 1
        return ALL[m.group(1)]
    out = ''.join(CALL.sub(name, s) if code else s for code, s in spoken(text))
    for trait, names in (('Alike', ALIKE.values()), ('Same', NAMES.values())):
        names = '|'.join(names)
        out = re.sub(r'\bf(?:32|64)::(' + names + r')\b', trait + r'::\1', out)
        asks = re.compile(r'(?:\.|' + trait + r'::)(?:' + names + r')\b')
        has = re.compile(r'\bsame::(?:\{[^}]*\b)?' + trait + r'\b')
        use = f"use {'crate' if '/matter/' in path.as_posix() else 'gem_matter'}::same::{trait};\n"
        # The tests at the end of a file are a place of their own, and see what is above them only if they say so.
        t = TESTS.search(out)
        top, tests = (out[:t.end()], out[t.end():]) if t else (out, '')
        code = lambda text: ''.join(s for c, s in spoken(text) if c)
        above = bool(has.search(code(top)))
        if asks.search(code(top)) and not above:
            # Before the first `use` at the edge of the file; without one, before the first line that is neither about the whole file nor empty.
            m = re.search(r'^(?:pub )?use ', top, re.M) or re.search(r'^(?!//!|#!\[|\s*$)', top, re.M)
            top, above = top[:m.start()] + use + top[m.start():], True
        if asks.search(code(tests)) and not has.search(code(tests)) and not (above and 'use super::*' in tests): tests = t.group(1) + use + tests
        out = top + tests
    code = ''.join(s for c, s in spoken(out) if c)
    # Nothing here can be put right by a word.
    for m in re.finditer(r'select_nth_unstable_by(?:_key)?\([^\n]*', code):
        if '.then' not in m.group(): lacks.append('select_nth_unstable_by, without a second key for equals')
    # A test may count with one: nothing of it gets into a world.
    if re.search(r'\bHash(?:Map|Set)\b', TESTS.split(code)[0]): lacks.append('HashMap out of a list of names: give it a `use` of its own')
    for m in ASKS.finditer(TESTS.split(code)[0]): lacks.append(m.group())
    return out, n, lacks

root = pathlib.Path(__file__).resolve().parent.parent
check, wrong, all_ = '--check' in sys.argv, 0, 0
for crate in ('matter', 'core'):
    for path in sorted((root / 'crates' / crate / 'src').rglob('*.rs')):
        if path.name == 'same.rs' and crate == 'matter': continue
        with open(path, encoding='utf8', newline='') as f: text = f.read()
        out, n, lacks = changed(text, path)
        for l in lacks: print(f'{path.relative_to(root)}: not the same everywhere, and not to be mended by this: {l}'); wrong = 1
        if out == text: continue
        all_ += n
        print(f"{path.relative_to(root)}: {n}{' to change' if check else ''}")
        if check: wrong = 1
        else:
            with open(path, 'w', encoding='utf8', newline='') as f: f.write(out)
print(f"{all_} calls {'to change' if check else 'changed'}")
sys.exit(wrong)
