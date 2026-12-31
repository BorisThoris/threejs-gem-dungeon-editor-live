//! What is known of an arm: every number of it is here, in metres, kilograms, seconds, newtons and radians.
//!
//! `Measured` stands behind what was read in a source, `Reckoned` behind what follows from such numbers, and `Estimated` behind
//! what nobody measured. The body is a man of 73 kg and 1.74 m (de Leva 1996).

use std::f32::consts::PI;

/// Whole degrees, as they stand in the tables.
pub const fn degrees(a: f32) -> f32 { a * PI / 180. }

/// So many metres is one unit of the view. A drawn fist is 0.21 of those across its four fingers, and a gloved one 9.5 cm. Reckoned.
pub const UNIT: f32 = 0.45;

/// From the middle of the shoulder to that of the elbow. Measured.
pub const UPPER: f32 = 0.2817;
/// From there to the middle of the wrist. Measured.
pub const FORE: f32 = 0.2689;
/// From the wrist to the middle of a closed fist. Estimated, from a palm of 8.6 cm.
pub const FIST: f32 = 0.070;
/// How much of its length an arm uses: it is never locked. Estimated.
pub const STRETCH: f32 = 0.985;

/// The middle between the shoulders, seen from the eye: behind it and below it. Estimated.
pub const SPINE: (f32, f32) = (-0.09, -0.22);
/// From there to a shoulder. Estimated, with the clavicle that follows from it.
pub const ASIDE: f32 = 0.18;
pub const CLAVICLE: f32 = 0.15;
/// How far a clavicle rises with a lifted arm and comes forward with an outstretched one. Measured: 6 to 10 and about 15 degrees.
pub const SHRUG: f32 = degrees(10.);
pub const REACHES: f32 = degrees(15.);
/// From which lift of the hand the clavicle rises, and up to which, as sines; and from which share of the arm's length it comes forward. Estimated.
pub const SHRUGS: (f32, f32) = (0., 0.9);
pub const FORWARD: (f32, f32) = (0.78, 1.);

/// What a segment weighs, how far along its middle of weight is, and how hard it is to turn across and about its length. Measured.
pub struct Segment { pub mass: f32, pub middle: f32, pub across: f32, pub about: f32 }
pub const UPPER_ARM: Segment = Segment { mass: 1.98, middle: 0.163, across: 0.0121, about: 0.0039 };
pub const FOREARM: Segment = Segment { mass: 1.18, middle: 0.123, across: 0.0063, about: 0.00125 };
pub const HAND: Segment = Segment { mass: 0.45, middle: 0.068, across: 0.0011, about: 0.0005 };

/// How far an elbow closes. Measured: a mean of 144.6 degrees in men.
pub const ELBOW: (f32, f32) = (degrees(4.), degrees(142.));
/// Palm down and palm up. Measured: means of 76.9 and 85, and 80 is used of the second.
pub const TWIST: (f32, f32) = (degrees(-77.), degrees(80.));
/// The wrist toward the palm and the back of the hand, and toward the little finger and the thumb. Measured: 70 to 76 and 65 to 75;
/// 35 and 20 to 25. Off straight in one of them it goes less far in the other: together they stay within an ellipse. Measured.
pub const BENDS: (f32, f32) = (degrees(-70.), degrees(65.));
pub const LEANS: (f32, f32) = (degrees(-35.), degrees(20.));
/// The upper arm turned about itself, inward and outward. Measured: 69 and 104.
pub const ROLLS: (f32, f32) = (degrees(-69.), degrees(104.));
/// How far across the body a lifted upper arm goes, and how far behind the side. Estimated.
pub const CROSSES: (f32, f32) = (degrees(-45.), degrees(130.));
/// Beyond this share of its way a joint is uncomfortable, and an arm looks for another way to hold the same thing. Estimated.
pub const EASY: f32 = 0.72;

/// A haft lies aslant in the palm by up to so much, once the grip is that of a handshake and the last fingers give. With the wrist
/// at its end this leaves some 20 degrees between the forearm and the haft, as with a point put forward. Estimated.
pub const SLANT: f32 = degrees(35.);
/// A hand that is further from the haft than this has let go of it. Estimated: the fingers still close round it.
pub const LETS_GO: f32 = 0.03;
/// How much of the elbow's side is told by the way the hand would go to the face; the rest is its weight. Estimated, after
/// Kim and Rosen (2012), whose rule alone was within 5 degrees.
pub const TO_FACE: f32 = 0.5;
/// The mouth, below the eye. Estimated.
pub const MOUTH: f32 = -0.08;
/// How fast an elbow comes round the line from the shoulder to the hand, and the hand round the haft, in radians a second. Estimated.
pub const SWINGS: f32 = degrees(600.);
pub const ROUNDS: f32 = degrees(700.);

/// Where a joint would be past its end, the elbow and the hand look for a better way in steps of so many seconds, and in so many of them
/// at most. Small ones, so that they go no further than they must and never by a leap. Estimated.
pub const MENDS: f32 = 0.003;
pub const MENDED: usize = 30;

/// What a joint can pull, one way and the other, at rest, in newton metres. The upper arm forward and back, aside and in, and about
/// itself: 75 and 95, 75 and 94, 45 and 30. Measured, on several groups of men.
pub const SHOULDER: [(f32, f32); 3] = [(75., 95.), (94., 75.), (45., 30.)];
/// Closing and opening the elbow. Measured.
pub const BICEPS: (f32, f32) = (79.5, 60.5);
/// Palm up and down. Estimated: no measured one was found.
pub const TURNS: (f32, f32) = (10., 10.);
/// To the back of the hand and to the palm, to the thumb and to the little finger. Measured.
pub const WRIST: [(f32, f32); 2] = [(14., 25.6), (11., 9.5)];
/// The arms of a delver against those measured. They are no stronger: a blow leaves them the time a real one takes.
pub const STRENGTH: f32 = 1.;
/// What one hand pushes against the other along a haft, in newtons. Estimated.
pub const COUPLE: f32 = 300.;
/// Without load a joint turns so fast, in radians a second: the shoulder, the elbow, the forearm, the wrist. The elbow measured at
/// 16.5, the others estimated.
pub const FASTEST: [f32; 7] = [18., 18., 30., 16.5, 30., 25., 25.];
/// How hollow the curve of force against speed is, and how much more is held than lifted. The first estimated, the second measured.
pub const HOLLOW: f32 = 0.3;
pub const HOLDS: f32 = 1.4;
/// The share of its strength an arm counts on when it judges how soon it has to slow down. Estimated.
pub const SPARES: f32 = 0.6;
/// Of what it wants to do an arm does at least this share, even if one joint has nothing to spare for it. Estimated.
pub const LEAST_OF_ALL: f32 = 0.5;
/// What share of its speed a joint loses to its own flesh, a second. Estimated.
pub const FLESH: f32 = 3.;
/// How fast an elbow comes round the line from the shoulder to the hand when an arm is on its own, in radians a second: 12 degrees a frame. Estimated.
pub const ELBOW_SWINGS: f32 = degrees(720.);
/// How much faster than that the elbow of the other hand gets out of a place where a joint would be past its end. Estimated.
pub const HURRIES: f32 = 1.5;
/// How soon a speed that is wanted is there, and how soon a place, in seconds. Estimated.
pub const QUICK: f32 = 0.022;
pub const SETTLES: f32 = 0.060;
/// How soon a muscle is drawn tight. Measured: some 40 ms.
pub const TIGHTENS: f32 = 0.040;
/// How slack the arm is after what it held has struck something, and for how long. Estimated.
pub const SLACK: f32 = 0.7;
pub const LOOSE: f32 = 0.06;
/// How far a heavy weapon that met nothing runs on past the line of the rules: for so many seconds as fast as it went of late, and so many
/// metres down. That is so for one whose weight pulls at the hand with `HEFT`, in kilogram metres, and a lighter one does as much less. What
/// was half a tenth of a second ago counts little (`FORGETS`). Estimated.
pub const RUNS_ON: f32 = 0.019;
pub const SAGS: f32 = 0.215;
pub const HEFT: f32 = 1.4;
pub const FORGETS: f32 = 0.060;
/// How much of that the hand does, how far the trunk turns after it in radians if it went `FLUNG` metres a second, and what share of its way
/// back up the haft a hand has gone when it is at its lowest. Estimated.
pub const FOLLOWS: f32 = 0.3;
pub const GOES_ALONG: f32 = degrees(8.);
pub const FLUNG: f32 = 4.;
pub const GATHERS: f32 = 0.5;
/// In what share of the time until the rules let its wearer act again it still goes down, and by which it is asked to be home, so that an
/// arm that is a little behind is there at the end. What share of the way up is getting into motion, and as much coming to rest. Estimated.
pub const SINKING: f32 = 0.12;
pub const HOME_BY: f32 = 0.95;
pub const EASES: f32 = 0.23;
/// A long haft with a heavy head has no time to stop down there and be thrown up again, and goes home in one sweep that uses all of the time.
/// How far down that is drawn, in what the head would sink by itself, and in what share of it the head comes to rest. Chosen from some
/// hundred pairs as those with which the arms of a man keep up best with three kilograms.
pub const DRAWN_DOWN: f32 = 1.45;
pub const COMES_IN: f32 = 0.28;
/// If the way home is cut short, what is asked for next is come over to in so many seconds. Estimated.
pub const TURNS_TO: f32 = 0.25;
/// How far from the straight way home a haft goes over the two postures it is brought up by, at the most. Estimated.
pub const OVER: f32 = 0.74;
/// For so long a maul sticks in what stops it. The rules have their own figure for every blow (`Swing::hold`). Estimated.
pub const STOPS: f32 = 0.033;
/// How far a hand hangs that has no strength left, in metres, and what the least of an arm's tension is. Estimated.
pub const SINKS: f32 = 0.07;
pub const LIMP: f32 = 0.45;

/// How far the hand and the end of what it holds may stay behind before they are helped along, in metres, and what share of the rest at
/// most is made up in one step. Estimated: a maul is swung over from one side to the other in the time of a sword, for which no arm
/// has the strength.
pub const LEASH: (f32, f32) = (0.05, 0.15);
pub const HELPED: f32 = 0.15;
/// The same once a blow is over, when a heavy head hangs, swings back and is brought home. Estimated.
pub const SLIPPED: (f32, f32) = (0.05, 0.20);

/// The shoulder is carried along no harder than this, in metres a second squared, and no joint is told to go faster than so many radians
/// a second. Both only keep a leaping target from tearing at the arm. Estimated.
pub const JOLT: f32 = 60.;
pub const WHIPS: f32 = 60.;
/// How often what a stopped joint had is shared out, where more than one is at its end. Reckoned.
pub const SHARED_OUT: usize = 4;
/// The least share of its strength that a hurt arm still pulls with. Estimated.
pub const LEAST: f32 = 0.2;
/// How free the arm still is of the rules' line when it is half live: the larger, the later it is taken hold of. Estimated.
pub const LETS_ASTRAY: f32 = 24.;
/// The same for a guard that is coming up. Less, since it is seen from its first moment on.
pub const LETS_LAG: f32 = 4.;
/// The second hand slides before its arm is quite stretched, at this share of the arm, and never nearer to the other than two fists are
/// wide, in metres. Estimated.
pub const NEVER_QUITE: f32 = 0.95;
pub const FISTS: f32 = 0.09;
/// How fast it slides at most, in metres a second. Estimated.
pub const RUNS: f32 = 5.;

/// What makes one way of holding worse than another, all against a joint at its very end, which counts as one. Estimated, all of them,
/// from pictures and from the measures of the tests. A joint away from its middle; the elbow away from its own place; what is not to be at all.
pub const AWAY: f32 = 0.15;
pub const UNEASE: f32 = 0.8;
pub const WALL: f32 = 120.;
/// The same for a blow: a metre off the reach it is to have, squared; a metre beyond an arm; one more length back along the line, where the
/// hand is seen less; the trunk a radian from where it would be, squared; and which share of its length a weapon is to lie away from the eye
/// at least, so that it is not on the brink of its line.
pub const REACHED: f32 = 6.;
pub const NEARLY: f32 = 0.96;
pub const BEYOND: f32 = 4000.;
pub const BACK: f32 = 0.4;
pub const TWISTS: f32 = 2.;
pub const BRINK: f32 = 0.2;
/// An edge that lies flat to the way it goes, if it goes at least so many radians a second.
pub const EDGES: f32 = 0.6;
pub const CUTS: f32 = 6.;
/// A hand a metre up or down the haft from where it would be, squared.
pub const SLIDES: f32 = 20.;
/// And from one moment to the next: an elbow that turns over, a hand that turns round the haft by a radian, a hand that runs a metre, and
/// how much more an elbow that does.
pub const LEAPS: f32 = 6.;
pub const TURNED: f32 = 0.4;
pub const HASTE: f32 = 40.;
pub const ELBOWS: f32 = 2.;
/// How fast an elbow comes round the line from the shoulder to the hand in a blow before it looks like a leap, in radians a second: 15
/// degrees a frame. And what it costs to be as fast again.
pub const SWIVELS: f32 = degrees(900.);
pub const FLASH: f32 = 24.;
/// A plan by which a weapon is once further than this from the line of the rules, as seen one tile ahead, is not one to strike with yet. Half of
/// what the arms are held to, since a blow is not always looked at in the same moments. Estimated.
pub const SOUND: f32 = 0.002;
/// What share of the time before a blow is live there is to come to its line. Estimated.
pub const APPROACH: f32 = 0.6;

/// How fast the trunk turns at most. Measured in batting and golf: 670 to 940 degrees a second.
pub const TRUNK_TURNS: f32 = degrees(900.);

pub const GRAVITY: f32 = 9.81;
/// So many steps a second, four to a tick of the rules.
pub const STEPS: f32 = 240.;

/// A picture of 90 degrees and 16 to 9 is so wide and so high, one tile ahead, and half a gloved fist is so big. What a blow pays for a fist that
/// is not whole in it: nobody hides the hand that strikes, if the joints let it be seen. Two hands on one haft have not the room for it. Estimated.
pub const PICTURE: (f32, f32) = (1., 9. / 16.);
pub const HALF_FIST: f32 = 0.05;
pub const HIDDEN: f32 = 100.;

/// What meets an edge. For how many seconds the hardest and the softest slow it down; how much what catches takes of its speed; what share of
/// that is left at least where it goes through; what share two hard things throw back, and how much of that is left where one gives way; and
/// for how long what catches holds on to it. Estimated: a hard blow is over in some milliseconds, a cut through flesh takes some hundredths.
pub const DRAGS: (f32, f32) = (0.003, 0.055);
pub const CATCHES: f32 = 0.5;
pub const PASSES: f32 = 0.25;
pub const SPRINGS: f32 = 0.45;
/// But no faster than this, in metres a second: the line of the rules is quicker than an arm, and what comes off a wall is not. Estimated.
pub const REBOUNDS: f32 = 4.5;
/// No arm brings a place on what it holds to something faster than this, in metres a second. The line of the rules is there in one leap at the
/// moment a blow lands, which is no speed that anything has. Estimated: the end of a sword goes some 10 to 15 in a hard cut, and its edge less, the nearer to the hand.
pub const ARRIVES: f32 = 9.;
pub const YIELDS: f32 = 0.25;
pub const HOLDS_ON: f32 = 0.15;
/// A blade of iron shivers at so many radians a second, if it is so long in metres; what share of a push goes into that; and how many swings
/// the hand on it leaves. Estimated.
pub const SHIVERS: (f32, f32) = (125., 0.8);
pub const SHAKES: f32 = 0.35;
pub const IN_HAND: f32 = 5.;
/// The trunk turned by a blow: how hard it is to turn, with the head and the other arm on it, in kilograms times square metres; what share of
/// a push an arm hands on to it; and how fast it comes back, in radians a second. Estimated.
pub const TRUNK: f32 = 0.6;
pub const HANDS_ON: f32 = 0.6;
pub const COMES_BACK: f32 = 14.;
