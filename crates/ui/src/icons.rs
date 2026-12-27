//! Small pictures, one character a pixel; `ink` says what each character means. `sheet` adds the dark outline, so every
//! icon reads over any floor.

/// The interface's own colours by letter. '.' is empty.
pub fn ink(c: u8) -> [u8; 4] {
    let [r, g, b] = match c {
        b'k' => [11, 9, 13], b'1' => [36, 31, 41], b'2' => [58, 51, 63], b'3' => [90, 81, 96], b'4' => [138, 128, 144], b'5' => [203, 196, 206], b'w' => [255, 255, 255],
        b'p' => [226, 207, 166], b'q' => [160, 138, 100], b'r' => [100, 80, 58],
        b'g' => [232, 176, 74], b'h' => [255, 224, 150], b'd' => [140, 92, 36],
        b'b' => [205, 56, 58], b'c' => [246, 128, 110], b'e' => [110, 28, 40],
        b't' => [70, 200, 190], b'u' => [206, 255, 244], b'v' => [28, 116, 128],
        b'o' => [246, 138, 48], b'y' => [255, 222, 118], b'm' => [176, 122, 222], b'n' => [96, 56, 138], b'l' => [150, 214, 246], b's' => [130, 196, 96],
        _ => return [0; 4],
    };
    [r, g, b, 255]
}

macro_rules! icons {
    ($($name:ident $art:literal)+) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Icon { $($name),+ }
        pub const ART: &[&str] = &[$($art),+];
    };
}
icons! {
Heart "
.bb...bb.
bccb.bbbb
bcbbbbbbb
bbbbbbbbe
.bbbbbbe.
..bbbbe..
...bbe...
....e...."
HeartEmpty "
.33...33.
3113.3113
311131113
311111113
.3111113.
..31113..
...313...
....3...."
Gem "
..uuuuu..
.uttuttv.
uttuuuttv
vvvvvvvvv
.tutttvv.
..tuttv..
...ttv...
....v...."
Key "
.gg........
h..g.......
h..ghhhhhh.
g..d...d.d.
.dd....d.d."
Lamp0 "
...3.3...
..3...3..
..33333..
.3444443.
.4.yyy.4.
.4yywyy4.
.4ywwwy4.
.4yywyy4.
.4oyyyo4.
.3444443.
..33333.."
Lamp1 "
...3.3...
..3...3..
..33333..
.3444443.
.4..y..4.
.4.yyy.4.
.4.ywy.4.
.4.yyy.4.
.4.ooo.4.
.3444443.
..33333.."
Lamp2 "
...3.3...
..3...3..
..33333..
.3444443.
.41111.4.
.41.y..4.
.41yyo.4.
.41yyo.4.
.41.o..4.
.3444443.
..33333.."
Lamp3 "
...3.3...
..3...3..
..33333..
.3444443.
.4111114.
.4111114.
.411o114.
.411o114.
.411d114.
.3444443.
..33333.."
Lamp4 "
...3.3...
..3...3..
..33333..
.3222223.
.3111113.
.3111113.
.3111113.
.3111113.
.3112113.
.3222223.
..33333.."
Kit "
qr......rq
pqr....rqp
.pqr..rqp.
..pqrrqp..
...pqqp...
..rqpqqr..
.rqp..pqr.
rqp....pqr
qp......pq"
EyeOpen "
....ppp....
..pp555pp..
.p55gkg55p.
p55gkkkg55p
.p55gkg55p.
..pp555pp..
....ppp...."
EyeHalf "
...........
....qqq....
..qqqqqqq..
qqqgkkkgqqq
.p55gkg55p.
..pp555pp..
....ppp...."
EyeShut "
...........
...........
4.........4
.44.....44.
..4444444..
.4..4.4..4.
....4.4...."
Ear "
..ppp..
.pqqqp.
pq...qp
pq.pq.p
.q..q.p
....q.p
...qqp.
...qp..
...p..."
Skull "
.ppppppp.
ppppppppq
pkkpppkkq
pkkpppkkq
pppqkqppq
.pppppqq.
..pkpkp..
..qpqpq.."
Crown "
g....g....g
gg..ghg..gg
ghg.ghg.ghg
ghhghhhghhg
gbhhhuhhhbg
ghhhhhhhhhd
ddddddddddd"
Bell "
....g....
...ghg...
..ghggd..
..ghggd..
..ghggd..
.ghgggdd.
ggggggddd
....d...."
Lock "
..444..
.4...4.
.4...4.
ggggggd
ghgkggd
gggkggd
ddddddd"
Blessed "
...l...
.l.w.l.
..www..
lwwwwwl
..www..
.l.w.l.
...l..."
Cursed "
m.....m
mm...mm
.mmmmm.
..mnm..
..mnm..
...m...
...n..."
HeatOn "
..c..
.cb..
.cbb.
.bbb.
bbybb
bbybe
.eee."
HeatOff "
.....
..3..
..3..
.313.
.313.
.333.
....."
Deed "
...ggg...
.gghhhgg.
.ghhwhhg.
ghhwwwhhd
ghwwwwwhd
ghhwwwhhd
.ghwhwhd.
.ggghggd.
...ddd..."
DeedOff "
...333...
.3311133.
.3111113.
311111113
311111113
311111113
.3111113.
.3311133.
...333..."
Check "
......h
.....hg
h...hg.
hg.hg..
.ghg...
..g...."
Cross "
c...c
cb.cb
.cbb.
.bcb.
cb.cb
b...b"
Swift "
h...h...
gh..gh..
.gh..gh.
..gh..gh
.gd..gd.
gd..gd..
d...d..."
Mire "
...s...
..sss..
..sss..
.sswss.
.sswss.
.sssss.
..sss.."
Gloom "
..mmm..
.mmn...
mmn....
mmn....
mmnn..m
.mmmmm.
..mmm.."
Sword "
.........55
........5w5
.......5w4.
......5w4..
.....5w4...
.g..5w4....
.gg5w4.....
..ggg......
..rggg.....
.rr..gg....
rr........."
Spear "
........555
.......5w55
......5w54.
......554..
.....r4....
....rq.....
...rq......
..rq.......
.rq........
rq.........
q.........."
Axe "
...55......
..5w45q....
.5w445qq...
.5w44qq5...
.5444q4w5..
..5.rq445..
...rq.55...
..rq.......
.rq........
rq.........
q.........."
Fist "
.pp.pp.pp.pp.
pppppppppppp.
pprpprpprppp.
pprpprpprpppp
pprpprpprpprp
ppppppppprrpp
.rpppppppppp.
..rrrrrrrrr.."
Kick "
.........qqq.
........qqqqr
qq.....qqqqr.
rqq...qqqqr..
rqqqqqqqqr...
rqqqqqqqr....
rqqqqqqr.....
rqqqrrr......
rqqr.........
.rr.........."
Boot "
...qqqq...
...qqqr...
...qqqr...
...qqqr...
..qqqqr...
.qqqqqqq..
qqqqqqqqqr
rrrrrrrrrr
rr.....rrr"
Guard "
..ggggg..
.ggggggg.
.ggooogg.
.ggooogg.
..ggggg..
..ggggg..
...ggg..."
Hand "
...p.p....
.p.p.p.p..
.p.p.p.p..
.p.p.p.p..
.ppppppp.p
.pppppppp.
.pppppppq.
..pppppq..
..qqqqq..."
Bag "
...qqqq...
..q....q..
.pppppppp.
.qpppppqr.
.rrrgdrrr.
.qqqggqqr.
.qqqqqqqr.
.qqqqqqqr.
..rrrrrr.."
Chart "
pp...pp...
ppp.ppppqp
pbp.pqppqp
ppbpppkkqp
pppbpqkkqp
pqpbpqppqp
pqpppqppqp
...pp...pp"
Bars "
gg..gg
gg..gg
gg..gg
gg..gg
gg..gg
gg..gg
dd..dd"
Tick "
h....
hh...
hhg..
hhgg.
hgg..
gg...
g...."
Dot "
.g.
ghg
.g."
MStairs "
......5
....555
....4.5
..554.5
..4...5
554...5
5555555"
MShop "
..ggg..
.ghhgd.
ghgdggd
ghgdggd
ghgdggd
.gggdd.
..ddd.."
MShrine "
...l...
..lll..
..lwl..
.lwlll.
.lwlll.
.lllll.
..lll.."
MNest "
.......
..utt..
..ttv..
r..v..r
qr.r.rq
rqqrqqr
.rrrrr."
MVault "
..555..
.5...5.
ggggggg
ggkkkgd
ggkkkgd
gggkggd
ddddddd"
MArena "
5.....5
45...54
.45.54.
..454..
.g5.5g.
.gg.gg.
g.....g"
MRune "
...m...
..m.m..
.m.m.m.
m.mmm.m
.m.m.m.
..m.m..
...m..."
MChest "
.......
.ggggg.
gqqqqqd
ggghggd
gqqkqqd
gqqqqqd
ddddddd"
MMark "
.gbbb..
.gbcbb.
.gbbbb.
.gbbb..
.g.....
.g.....
.d....."
MDraft "
.ll....
l..l..l
....ll.
.ll....
l..l..l
....ll.
......."
MSkull "
.ppppp.
ppppppp
pkpppkp
pkkpkkp
.ppkpp.
.ppppp.
.p.p.p."
MStart "
..222..
.2...2.
2..5..2
2.555.2
2..5..2
2..5..2
2222222"
Question "
.44.
4..4
...4
..4.
.4..
....
.4.."
Cursor "
g...........
hg..........
hhg.........
hhhg........
hhhhg.......
hhhhhg......
hhhhhhg.....
hhhhhhhg....
hhhhgggdd...
hhghg.......
hg.dhg......
g...hg......
....dd......"
MouseL "
..ggg55..
.gghg555.
.gghg555.
.gggg555.
.4444444.
.5555555.
.5555554.
.5555554.
.5555544.
..55544..
...444..."
MouseR "
..55ggg..
.555gghg.
.555gghg.
.555gggg.
.4444444.
.5555555.
.5555554.
.5555554.
.5555544.
..55544..
...444..."
PadFace "
...33333...
..3222223..
.322222223.
32222222223
32222222223
32222222223
32222222223
32222222223
.322222223.
..3222223..
...11111..."
PadDpad "
....444....
....454....
....444....
44444444444
45444444454
44444444444
....444....
....454....
....444...."
PadStart "
.33333333333.
3222222222223
3225555555223
3222222222223
3225555555223
3222222222223
.11111111111."
PadBack "
.33333333333.
3225555222223
3225225552223
3225555225223
3222252225223
3222255555223
.11111111111."
ArrowL "
...g
..hg
.hgg
hggg
.ggg
..gg
...d"
ArrowR "
g...
gh..
ggh.
gggh
ggg.
gg..
d..."
ArrowU "
...h...
..hgh..
.hgggh.
hgggggd"
ArrowD "
hgggggd
.ggggd.
..ggd..
...d..."
SoundIn "
......l
...l..l
.l..l.l
l.l.l.l
.l..l.l
...l..l
......l"
Star "
...h...
...h...
..hwh..
hhwwwhh
..hwh..
...h...
...h..."
Me "
...w...
..www..
..www..
.wwwww.
.wwwww.
www.www
w.....w"
Shot "
..55..
.5445.
.4443.
55.355
544443
.33.33"
MiniSword "
.......5
......55
.....55.
.g..54..
..g44...
..gg....
.r..g...
r......."
MiniSpear "
......55
......54
.....q3.
....q...
...q....
..q.....
.q......
q......."
MiniAxe "
...545..
..55q4..
..54.q4.
...q..3.
..q.....
..q.....
.q......
.q......"
MiniPistol "
........
5.......
35555555
.4444444
qq4.g...
qqq.....
qq......
........"
MiniBlunder "
.......5
......55
q.555554
qq444444
qqq.3355
q..g...5
........
........"
Turn "
...pppp..
..p....p.
.p.....pp
.......p.
.p.......
pp.....p.
.p....p..
..pppp..."
PowerSet "
...l...
.l.l.l.
..lul..
lluwull
..lul..
.l.l.l.
...l..."
PowerDraw "
bb...bb
bb...bb
bb...bb
bb...bb
bbb.bbb
.bbbbb.
..eee.."
PowerMend "
ss...ss
.ss.ss.
..sws..
...s...
..sws..
.ss.ss.
ss...ss"
StuffIron "
.......
..555..
.54445.
5444445
5444445
4333334
......."
StuffBone "
.pp.pp.
.ppppp.
...p...
...p...
...p...
.ppppp.
.pp.pp."
StuffWood "
.qqqqq.
q.....q
q.qqq.q
q.q.q.q
q.qqq.q
q.....q
.qqqqq."
StuffStone "
555.555
555.555
.......
5555555
5555555
.......
555.555"
StuffGem "
...t...
..tut..
.tuutt.
tuutttv
.ttttv.
..ttv..
...v..."
StuffOther "
.......
...5...
..5.5..
.5...5.
..5.5..
...5...
......."
Bile "
s.s.s.s
.......
ss.s.ss
sssssss
sssssss
.sssss.
..sss.."
Hammer "
.44444.
4555554
4555554
.44444.
...q...
...q...
...q..."
Drop "
...t...
..ttt..
.ttttt.
.tuuttv
ttuttvv
tttttvv
.ttvvv."
Blood "
...b...
..cb...
..cbb..
.cbbbb.
.cbbbe.
.bbbbe.
..bee.."
Cold "
...l...
.l.l.l.
..lll..
lllwlll
..lll..
.l.l.l.
...l..."
Burn "
..o....
..oo.o.
.ooo.oo
.oyoooo
ooyyoyo
oyywyyo
.oywyo."
ArmHurt "
.pp....
pppp..o
.pp..o.
.pp...o
.ppppp.
..ppppp
......."
LegHurt "
..pp...
..pp..o
..pp.o.
..pp..o
..pp...
..pppp.
..ppppp"
MiniPick "
.5444...
...4544.
....q.44
...q...4
..q....5
..q.....
.q......
q......."
MCave "
..555..
.55444.
55kkk44
54kkk43
54kkk43
54kkk43
4.....3"
MCellar "
gg...gg
gghhhgd
g.....d
ghhhhgd
g.....d
ghhhhgd
d.....d"
MLamp "
..ggg..
.g...d.
.ggggd.
.gywyd.
.gyyyd.
.ggggd.
...d..."
MBell "
...d...
..ggd..
..gyg..
.ggggd.
.ggygd.
ggggggd
...d..."
MShore "
...v...
..vlv..
.vlulv.
vlululv
.vlulv.
..vlv..
...v..."
MFootpath "
..5....
.544...
5544.5.
54..544
...5544
..55444
.554443"
MLookout "
.....h.
....hhh
..g..h.
.ggg...
gggyd..
..d....
.ddd..."
}
