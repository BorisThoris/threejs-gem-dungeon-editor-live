//! The delver's face on the status strip: five heads, half drawn and mirrored, and the moods laid over them.
//! Every head keeps its eyes on row 13 and its mouth on row 17, so one set of moods fits all.

use crate::icons::ink;

pub const SIDE: usize = 24;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Mood { Calm, Left, Right, Blink, Wide, Hurt, Grin }
pub const MOODS: [Mood; 7] = [Mood::Calm, Mood::Left, Mood::Right, Mood::Blink, Mood::Wide, Mood::Hurt, Mood::Grin];

/// In `Delver` order. s S d: skin, light to dark. 1 2 3: cloth. 4 5, 6 7: trimmings. h H: hair.
const HEADS: [&str; 5] = [
"............
........kkkk
......kk1111
.....k112222
....k1122222
...k11222333
...k1223333k
...k122kkkkk
..k1223kdddd
..k122kdSSSS
..k122kdSSSS
..k122kSSSSS
..k122kSSSSS
..k122kSSSSS
..k122kdSSSs
..k1223kSSSs
...k122kSSSS
...k1223kSSS
...k1223kdSS
..k112233kdd
.k11222233kk
k11222223333
k12222222333
k22222222233",
".........kkk
........k111
.......k1122
.......k1222
.......k1222
......k12222
......k44444
..kkkk555555
kk1111222222
k11222222333
.kk333333333
...kkkkddddd
......kSSSSS
......kSSSSS
......kSSSSs
......kSSSSs
......kdSSSS
.....kkdSSSS
....k66kdSSS
...k66677ddd
..kk66667777
.k11k6667777
k1122kk66777
k12222k66777",
"............
............
.......kkkkk
.....kk44444
....k4445555
....k4455555
....k455kkkk
....kkkk6677
....k55k6677
....k5kkkkkk
....kkdddddd
...kSkSSSSSS
...kSkSSSSSS
...kdkSSSSSS
....kkSSSSSs
.....khSSSSs
.....khhhSSS
.....khhhSSS
.....kHhhhhh
......kHhhhh
...kkk1kHHhh
.kk111122kHH
k11112222233
k11222222333",
"............
......kkkkkk
.....k444444
....k4455555
....k4555555
....k4555555
...kkkkkkkkk
..k111112222
...kkkkkkkkk
....khdddddd
....khSSSSSS
...kSkSSSSSS
...kSkSSSSSS
...kdkSSSSSS
....kkSSSSSs
.....kSSSSSs
.....kdSSSSS
......kSSSSS
......kdSSSS
.......kkddd
....kkk1kkSS
..kk111112kk
.k1166122222
k11166622222",
".......55555
.....5544444
....544kkkkk
...54.k11111
...54k111222
..54.k112222
..54.k122222
..54k1122kkk
..54k112kddd
..54k12kSSSS
...5k12kSSSS
...54k2kSSSS
....5k2kSSSS
....5k2kSSSS
.....k2kSSSs
.....k22kSSs
.....k122kSS
.....k122kSS
.....k1223dd
....k1122333
...k11122222
..k111266222
.k1111266222
k11111266222",
];
type C = [u8; 3];
/// Skin (3), cloth (3), trimmings (4), hair (2).
const COATS: [[C; 12]; 5] = [
    [[214, 152, 116], [184, 118, 88], [116, 68, 56], [172, 106, 66], [132, 74, 48], [84, 46, 36], [0; 3], [0; 3], [0; 3], [0; 3], [90, 60, 44], [60, 40, 34]],
    [[232, 176, 138], [206, 142, 108], [128, 76, 74], [146, 104, 176], [104, 70, 134], [64, 42, 88], [240, 188, 88], [44, 28, 60], [82, 190, 160], [46, 126, 114], [70, 50, 60], [44, 32, 44]],
    [[206, 150, 116], [174, 114, 86], [110, 66, 54], [110, 136, 74], [74, 98, 54], [46, 62, 40], [146, 104, 66], [104, 70, 46], [190, 246, 230], [78, 170, 164], [206, 200, 190], [146, 140, 138]],
    [[238, 186, 144], [212, 150, 108], [134, 82, 66], [126, 178, 226], [78, 128, 186], [46, 78, 126], [226, 104, 82], [172, 60, 54], [244, 200, 92], [186, 136, 52], [122, 66, 40], [82, 44, 30]],
    [[196, 142, 108], [164, 106, 80], [98, 60, 54], [244, 238, 224], [204, 196, 186], [144, 134, 138], [188, 130, 48], [250, 208, 110], [196, 52, 52], [128, 32, 42], [60, 44, 40], [40, 30, 30]],
];
const WHITE: C = [238, 232, 220];
const LIP: C = [112, 48, 48];

fn dye(who: usize, c: u8) -> [u8; 4] {
    let Some(i) = b"sSd1234567hH".iter().position(|k| *k == c) else { return ink(c) };
    let [r, g, b] = COATS[who][i];
    [r, g, b, 255]
}

pub fn paint(who: usize, mood: Mood) -> Vec<[u8; 4]> {
    let rows: Vec<&[u8]> = HEADS[who].lines().map(str::as_bytes).collect();
    let mut px = vec![[0u8; 4]; SIDE * SIDE];
    for y in 0..SIDE { for x in 0..SIDE {
        let near = x < SIDE / 2;
        let c = rows[y][if near { x } else { SIDE - 1 - x }];
        let mut p = dye(who, c);
        // Lit from the left, like everything else.
        if !near && c != b'k' { for v in &mut p[..3] { *v = (*v as f32 * if x < 15 { 0.92 } else { 0.76 }) as u8; } }
        px[y * SIDE + x] = p;
    } }
    let mut dot = |x: usize, y: usize, [r, g, b]: C| px[y * SIDE + x] = [r, g, b, 255];
    let (dark, black) = (COATS[who][2], [16, 11, 16]);
    let brow = COATS[who][11];
    for eye in [8, 13] {
        let outer = if eye == 8 { [0, 1, 2] } else { [2, 1, 0] };
        match mood {
            Mood::Blink => for i in 0..3 { dot(eye + i, 11, brow); dot(eye + i, 13, dark); },
            Mood::Hurt => { dot(eye + outer[0], 11, black); dot(eye + outer[1], 12, black); dot(eye + outer[2], 13, black); dot(eye + outer[1], 13, dark); dot(eye + outer[0], 14, dark); }
            Mood::Wide => for i in 0..3 { dot(eye + i, 10, brow); dot(eye + i, 12, WHITE); dot(eye + i, 13, if i == 1 { black } else { WHITE }); },
            _ => {
                let pupil = match mood { Mood::Left => 0, Mood::Right => 2, _ => 1 };
                for i in 0..3 { dot(eye + i, 13, if i == pupil { black } else { WHITE }); if mood == Mood::Grin { dot(eye + i, 12, brow); } else { dot(eye + i, 11, brow); } }
            }
        }
    }
    match mood {
        Mood::Wide => for x in 11..13 { dot(x, 16, black); dot(x, 17, LIP); dot(x, 18, black); },
        Mood::Hurt => for x in 9..15 { dot(x, 16, black); dot(x, 17, if x == 9 || x == 14 { black } else { WHITE }); dot(x, 18, black); },
        Mood::Grin => { dot(8, 15, black); dot(15, 15, black); for x in 9..15 { dot(x, 16, if x == 9 || x == 14 { black } else { WHITE }); if x > 9 && x < 14 { dot(x, 17, black); } } }
        _ => for x in 10..14 { dot(x, 17, LIP); },
    }
    px
}
/// A cut over the left brow and what has come of it: laid over any mood on the last life.
pub fn blood() -> Vec<[u8; 4]> {
    let mut px = vec![[0u8; 4]; SIDE * SIDE];
    for (x, y) in [(8, 9), (9, 9), (9, 10), (8, 10), (7, 11), (7, 12), (7, 13), (7, 14), (8, 15), (8, 16), (8, 17), (14, 15), (15, 16)] { px[y * SIDE + x] = ink(if x > 12 || y > 15 || y == 9 { b'e' } else { b'b' }); }
    px
}
