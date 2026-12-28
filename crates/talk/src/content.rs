//! What they say. Dry, short and literal; kind to nobody, and never explaining. Every row is true when it is said, unless it
//! says why not. How a row is written is in `rules::Row`.

use crate::facts::Fact;
use crate::rules::*;

/// What a value is said as, step by step, where the number itself is too much.
pub const STEPS: &[(Fact, &[(i32, &str)])] = &[
    (Fact::YouIron, &[(0, "A pinch"), (10, "Ten grains"), (20, "Twenty grains"), (40, "Forty grains"), (100, "A hundred grains"), (300, "Too many grains")]),
];

/// Whatever a slot may be filled with, so that all of it can be recorded. What is on no list is not said aloud.
pub enum Fill { Words(&'static [&'static str]), Numbers(i32, i32) }
pub const FILL: &[(Fact, Fill)] = &[
    (Fact::YouAt, Fill::Words(&["barrel", "door", "pillar", "brazier", "chest", "crate", "arch", "stair"])),
    (Fact::YouStep, Fill::Words(&["water", "oil", "slag", "blood", "ice", "mud"])),
    (Fact::HereGroans, Fill::Words(&["beam", "arch", "pillar"])),
    (Fact::FriendGone, Fill::Words(&["Seven", "Two", "Eleven"])),
    (Fact::FriendFell, Fill::Words(&["Nine", "Four"])),
    (Fact::WardenKnocks, Fill::Numbers(1, 9)),
    (Fact::YouGems, Fill::Numbers(3, 9)),
    (Fact::YouFloors, Fill::Numbers(1, 4)),
];

/// Turns of phrase that depend on one value: the row it names, or the one called `else`.
pub const PARTS: &[(&str, &[(&str, &[&str])])] = &[
    ("walls", &[("stone", &["It's stone. It doesn't mind."]), ("wood", &["It's wood. It'll rot. We did."]), ("ice", &["It's ice. It's meant to be."]), ("iron", &["It's iron. Let it sulk."]), ("else", &["It's a wall. Leave it."])]),
    ("bars", &[("ice", &["It's ice, and you've a lantern. #beg#"]), ("wood", &["It's only wood. You've a blade."]), ("iron", &["It's iron. Do you know any bile?"]), ("else", &["They're bars. Think of something."])]),
    ("beg", &[("", &["Take your time.", "I'll wait.", "Do the sum."])]),
    ("smell", &[("blood", &["I smell blood."]), ("oil", &["I smell oil."]), ("smoke", &["Something's burning."]), ("else", &["I smell something."])]),
    ("nose", &[("blood", &["I haven't any."]), ("oil", &["I don't run on it."]), ("smoke", &["I'd have said."]), ("else", &["I haven't a nose."])]),
    ("drip", &[("water", &["You're dripping on the accounts.", "That's water. The ledger can't swim."]), ("oil", &["You're shedding oil. Keep off the candle."]), ("slag", &["Your boots are alight. Outside, please."]), ("else", &["Wipe your feet."])]),
    ("death", &[("fire", &["You burned, I heard. The coat's improved.", "Burned, was it? I'd kept your place."]), ("slag", &["Slag, I heard. Nobody sent flowers."]), ("fall", &["The roof, I heard. It does that."]), ("else", &["Back again. I'd kept your place."])]),
    ("knees", &[("", &["That's somebody's knee.", "That was a hinge, or a man.", "I won't ask who."])]),
    ("blunt", &[("stone", &["You've been hitting stone. It won."]), ("iron", &["You've been hitting iron. It hit back."]), ("bone", &["Bone never did that. What else?"]), ("else", &["What did you do to this?"])]),
    ("fix", &[("", &["Give it here.", "Sit down. Not there."])]),
];

pub const ROWS: &[Row] = &[
    // ---------------------------------------- the dead, among themselves
    Row { id: "bells", on: "quiet", who: "leads", say: &["That's nine bells.", "Shift's up."], asks: "bells", ..ROW },
    Row { id: "bells_who", on: "bells", who: "literal", say: &["Nobody rang them.", "It was up yesterday."], asks: "count", pairs: true, ..ROW },
    Row { id: "bells_count", on: "count", who: "counts", say: &["Then who's counting?", "Did nobody tell them upstairs?"], asks: "counter", pairs: true, ..ROW },
    Row { id: "bells_you", on: "counter", who: "frets", say: &["You are, Nine. You always are.", "I thought you were upstairs."], pairs: true, ..ROW },
    Row { id: "gone", on: "quiet", who: "frets", when: "friend.gone", say: &["{friend.gone}'s not back.", "Has anyone seen {friend.gone}?"], asks: "gone", ..ROW },
    Row { id: "gone_where", on: "gone", who: "leads", when: "friend.gone", say: &["{friend.gone}'s in the corridor."], asks: "gone_all", ..ROW },
    Row { id: "gone_all", on: "gone_all", who: "literal", when: "friend.gone", say: &["All of him?"], asks: "gone_most", ..ROW },
    Row { id: "gone_most", on: "gone_most", who: "counts", when: "friend.gone", say: &["Most.", "I counted twice. Most."], ..ROW },
    Row { id: "wall", on: "quiet", who: "frets", when: "here.wall here.floor=water", say: &["The wall's wet again."], asks: "wall", ..ROW },
    Row { id: "wall_is", on: "wall", who: "leads", when: "here.wall", say: &["#walls.here.wall#"], ..ROW },
    Row { id: "name", on: "quiet", who: "dead frets", say: &["I had a name once. It was longer."], asks: "name", ever: true, odds: 3.0, ..ROW },
    Row { id: "name_is", on: "name", who: "counts", say: &["It's on the wall. You're spelled wrong."], ever: true, ..ROW },
    Row { id: "step", on: "heard", who: "dead leads", when: "you.step", say: &["That was a foot.|In {you.step}.", "Somebody's about.|In {you.step}."], asks: "ours", haste: 1.0, ..ROW },
    Row { id: "noise", on: "heard", who: "dead leads", when: "you.noise !you.step", say: &["That was a foot.", "Somebody's about.", "Something's walking.", "Listen."], asks: "ours", haste: 1.0, ..ROW },
    Row { id: "ours", on: "ours", who: "dead frets", say: &["One of ours?"], asks: "drag", ..ROW },
    Row { id: "drag", on: "drag", who: "leads", when: "you.noise", say: &["Ours drag.", "Ours are all here. Mostly."], ..ROW },
    Row { id: "smell", on: "smelt", who: "dead leads", when: "here.smells", say: &["#smell.here.smells#"], asks: "yours", ..ROW },
    Row { id: "smell_yours", on: "yours", who: "literal", when: "here.smells", say: &["Is it yours?"], asks: "nose", ..ROW },
    Row { id: "smell_nose", on: "nose", who: "leads", when: "here.smells", say: &["#nose.here.smells#"], ..ROW },
    Row { id: "answered", on: "answered", who: "dead frets", say: &["That one came from below.", "That last one wasn't the Warden."], asks: "host", haste: 1.0, ..ROW },
    Row { id: "host", on: "host", who: "leads", say: &["That's the Host. He's been told.", "The Host. He's particular about numbers."], ..ROW },
    Row { id: "light", on: "saw", who: "dead", when: "you.lamp you.at", say: &["Light.|By the {you.at}.", "There's a lamp.|By the {you.at}.", "It's brought a lamp."], haste: 1.0, ..ROW },
    Row { id: "dark", on: "dark", who: "dead frets", when: "!you.lamp you.at", say: &["It's put its lamp out. Perhaps it left."], asks: "dark", ..ROW },
    Row { id: "dark_look", on: "dark", who: "leads", when: "you.at", say: &["Nobody leaves.|Try behind the {you.at}.", "They always hide.|Try behind the {you.at}."], ..ROW },
    Row { id: "dark_nobody", on: "looked", who: "literal", when: "you.at", say: &["Nobody here.|There's a {you.at}."], ..ROW },
    // ---------------------------------------- fighting
    Row { id: "there", on: "saw", who: "dead frets", when: "you.at=you", say: &["Nine! Behind you!"], haste: 3.0, ..ROW },
    Row { id: "seen", on: "saw", who: "dead", when: "you.at", say: &["There!|By the {you.at}."], haste: 1.5, ..ROW },
    Row { id: "company", on: "saw", who: "dead", when: "you.seen !you.at", say: &["There it is!", "It's in here!"], haste: 1.5, ..ROW },
    Row { id: "looked", on: "looked", who: "dead leads", when: "!you.at", say: &["Gone. They do that.", "Nothing. Write that down."], ..ROW },
    Row { id: "arm", on: "hurt", who: "dead", when: "me.arms=1", say: &["That was my arm.", "I was using that arm."], asks: "arm", haste: 2.0, ..ROW },
    Row { id: "arm_back", on: "arm", who: "dead literal", when: "friend.arms=1", say: &["Do you want it back?", "It's still moving, Nine."], asks: "after", haste: 1.0, ..ROW },
    Row { id: "arm_after", on: "after", who: "leads", when: "me.arms=1", say: &["After.", "Leave it. It knows the way."], haste: 1.0, ..ROW },
    Row { id: "empty", on: "heard", who: "dead leads", when: "you.empty", say: &["It's empty. Four, go round by the left.", "No powder! Four, get round behind it."], haste: 2.0, ..ROW },
    Row { id: "cut_what", on: "cut", who: "literal", when: "line.cut", say: &["Do what, Nine?", "Go on, Nine. I'm listening."], haste: 1.0, ..ROW },
    Row { id: "legs", on: "hurt", who: "dead leads", when: "me.legs=0", say: &["I'm shorter.", "That's the stairs out, then."], haste: 2.5, ..ROW },
    Row { id: "oil", on: "saw", who: "dead frets", when: "here.floor=oil you.fire", say: &["That's oil you're in, Nine.", "Nine. You're standing in the oil."], asks: "oil", haste: 1.5, ..ROW },
    Row { id: "oil_know", on: "oil", who: "leads", when: "here.floor=oil", say: &["I know what it is.", "Then don't let it see."], haste: 1.0, ..ROW },
    Row { id: "burn", on: "hurt", who: "dead literal", when: "me.burning", say: &["I'm on fire, Nine.", "Nine, I've caught."], asks: "burn", haste: 3.0, ..ROW },
    Row { id: "burn_see", on: "burn", who: "leads", when: "friend.burning", say: &["I can see that. Stay over there.", "Yes. Not towards me!"], haste: 3.0, ..ROW },
    Row { id: "water", on: "saw help", who: "dead leads", when: "friend.burning here.water", say: &["Water, Four! Get in it!", "Lie down in the water, Four!"], haste: 3.0, ..ROW },
    Row { id: "out", on: "eased", who: "dead literal", when: "!me.burning me.wet=water", say: &["I'm out. I'm hot to hold.", "Out. It took my good side."], asks: "out", ..ROW },
    Row { id: "out_so", on: "out", who: "leads", when: "!friend.burning", say: &["Then don't hold anything.", "Good. Stop waving."], ..ROW },
    Row { id: "fell", on: "fell", who: "dead frets", when: "friend.fell", say: &["{friend.fell}?"], haste: 2.0, ..ROW },
    Row { id: "fell_bell", on: "after_fell", who: "dead literal", when: "friend.fell", say: &["That's the bell. You can get up."], ..ROW },
    Row { id: "alone", on: "alone", who: "dead", when: "me.alone", say: &["It's only me, then.", "Four accounted for."], haste: 1.0, ..ROW },
    Row { id: "spare", on: "lowered", who: "dead frets", when: "you.lowered me.alone", say: &["You're not going to?", "Is that it?"], ..ROW },
    Row { id: "spare_thanks", on: "left_be", who: "dead frets", when: "you.lowered", say: &["I'll say I never saw you."], sets: Some(Fact::YouSpared), ..ROW },
    Row { id: "axe", on: "saw", who: "dead leads", when: "you.weapon=axe", say: &["It has an axe. Mind your knees."], haste: 1.5, ..ROW },
    Row { id: "alight", on: "saw near look", who: "flatters", when: "you.burning", say: &["You're on fire. Not near me!"], haste: 3.0, ..ROW },
    Row { id: "thin", on: "saw", who: "delver", when: "you.hearts<=1", say: &["There's not much of you left. Sit behind me."], haste: 1.5, ..ROW },
    // ---------------------------------------- and again, another day
    Row { id: "took", on: "saw", who: "dead leads", when: "you.took=arm", say: &["You. You had my arm.", "That's the one that had my arm."], asks: "know", haste: 2.5, ever: true, tells: 2.0, ..ROW },
    Row { id: "never_saw", on: "know", who: "dead literal", when: "you.spared", say: &["That's the one I never saw."], asks: "never", haste: 1.0, ever: true, ..ROW },
    Row { id: "never_twice", on: "never", who: "leads", say: &["You said nobody came.", "Never saw it where?"], asks: "twice", haste: 1.0, ever: true, ..ROW },
    Row { id: "twice", on: "twice", who: "literal", when: "you.spared", say: &["And I'll say so again.", "I'm not seeing it now."], ever: true, ..ROW },
    Row { id: "new_arm", on: "quiet", who: "dead leads", when: "me.arm_of=wood", say: &["The new one's a table leg.", "This one's oak. It was a chair."], asks: "new_arm", ..ROW },
    Row { id: "new_arm_ask", on: "new_arm", who: "literal", when: "friend.arms=2", say: &["Does it hold a cup?", "Which end is the hand?"], ..ROW },
    Row { id: "likes_fire", on: "saw", who: "dead leads", when: "you.fire here.floor=oil you.took", say: &["It likes fire. Off the oil, Four.", "Mind the oil. This one burns things."], haste: 2.5, ..ROW },
    // ---------------------------------------- the counter
    Row { id: "back", on: "enter", who: "trades", when: "you.died you.runs>=2", say: &["#death.you.died#"], ..ROW },
    Row { id: "drip", on: "enter look", who: "exact", when: "you.wet", say: &["#drip.you.wet#"], ..ROW },
    Row { id: "bleed", on: "look", who: "exact", when: "you.bleeding", say: &["Bleed on the left. The right is stock.", "Not on the counter. That's extra."], ..ROW },
    Row { id: "plates", on: "look", who: "trades", when: "you.plates", say: &["Those plates had a man in them.", "I sold him those. No refunds."], ..ROW },
    Row { id: "knocks", on: "heard", who: "trades exact", when: "warden.knocks", say: &["{warden.knocks} knocks.|That'll be yours.", "{warden.knocks} knocks.|It counts what you carry."], haste: 1.0, ..ROW },
    Row { id: "glass", on: "asked", who: "a_sale", when: "goods.cracked", say: &["Sound glass, friend. Not a mark on it.", "Good as new, friend. Newer."], lie: "he has seen the crack, and wants the sale; he says \"friend\" only when he lies", ..ROW },
    Row { id: "glass_ok", on: "asked", who: "trades", when: "!goods.cracked", say: &["It's a lantern. It's dark. You'll manage."], ..ROW },
    Row { id: "glass_seen", on: "found_out", who: "trades", when: "goods.cracked", say: &["Ah. That mark. Half, then."], ..ROW },
    Row { id: "leave", on: "leaving", who: "trades", say: &["Come back. Or don't, and I'll buy it back.", "Go quietly. I have to live here."], ..ROW },
    // ---------------------------------------- behind bars
    Row { id: "psst", on: "saw", who: "shut", when: "you.at", say: &["You there. With the legs.", "Oh, good. A face with a person."], ..ROW },
    Row { id: "bars", on: "near", who: "shut", when: "me.shut", say: &["#bars.me.shut#"], ..ROW },
    Row { id: "pipes", on: "heard", who: "out", when: "warden.near", say: &["That's just the pipes. Honest.", "Knocking? It's the damp. Honest."], lie: "he knows the knock, and wants you to stay; he says \"honest\" only when he lies", ..ROW },
    Row { id: "why_shut", on: "quiet", who: "shut flatters", when: "me.shut", say: &["I'm in for counting. I counted wrong.", "It was a small gem. It was a big Warden."], ..ROW },
    Row { id: "going", on: "leaving", who: "shut", when: "me.shut", say: &["No, go on. I've the bars to talk to."], ..ROW },
    Row { id: "free", on: "freed", who: "flatters", when: "!me.shut", say: &["I owe you. I'm very bad at owing.", "You're a saint. Which way's out?"], ..ROW },
    Row { id: "run_now", on: "saw", who: "flatters", when: "warden.near !me.shut", say: &["It wasn't the pipes!"], haste: 2.5, ..ROW },
    // ---------------------------------------- somebody else's run
    Row { id: "behind", on: "saw", who: "delver", when: "warden.near", say: &["Don't shout. It's just behind me.", "Keep walking. It's not far back."], haste: 1.0, ..ROW },
    Row { id: "lamp", on: "saw", who: "delver", when: "warden.near you.lamp", say: &["Lamp down. Down!", "Your lamp. Put it down!"], haste: 2.5, ..ROW },
    Row { id: "count", on: "quiet look", who: "delver", when: "you.gems>=3", say: &["{you.gems} gems.|It can count, you know.", "{you.gems} gems?|I'd walk behind you. Far."], ..ROW },
    Row { id: "groans", on: "heard", who: "delver", when: "here.groans", say: &["That {here.groans} is talking.|Move!", "Hear that {here.groans}?|Not under it!"], haste: 3.0, ..ROW },
    Row { id: "part", on: "leaving", who: "hurries", say: &["If I'm late, don't wait. I wouldn't.", "See you up there. One of us, anyway."], ..ROW },
    Row { id: "minutes", on: "quiet", who: "hurries", when: "!here.groans", say: &["Eight minutes to the stair. Six if chased."], ..ROW },
    // ---------------------------------------- above
    Row { id: "lost", on: "enter", who: "above", when: "you.floors>=1 you.died", say: &["{you.floors} down, and none back up.", "{you.floors} down. I had you at three."], ..ROW },
    Row { id: "blunt", on: "look", who: "mends", when: "you.edge", say: &["#blunt.you.edge#|#fix#"], ..ROW },
    Row { id: "iron", on: "asked", who: "mends", when: "you.iron", say: &["{you.iron} of iron.|#knees#"], ..ROW },
    Row { id: "soaked", on: "quiet", who: "above", when: "here.floor=water", say: &["Rain. The anvil hates it. So do I."], ..ROW },
    Row { id: "bring", on: "leaving", who: "mends", when: "you.runs>=2", say: &["Bring it back. Or send it. I'm not proud.", "Come up this time. I've started a tally."], ..ROW },
];

/// What the two dead have to say to each other when nothing happens.
pub const TOPICS: &[Topic] = &[
    Topic { id: "knock", frets: false, when: "warden.knocks", turns: &[&["The Warden's counting.|{warden.knocks}.", "{warden.knocks} knocks.|That's the Warden, counting."], &["How does it know?", "Who tells it?"], &["It counts. It's all it does."], &["Like you, Nine."], &["I have other interests.", "I'm better company."]] },
    Topic { id: "beam", frets: true, when: "here.groans", turns: &[&["That {here.groans} is moving.", "Listen to that {here.groans}."], &["It's been falling since I got here."], &["Should we stand somewhere else?", "Shall we move?"], &["And miss it?", "You go. I've bet on it."]] },
    Topic { id: "pay", frets: true, when: "", turns: &[&["When do we get paid?", "Are we paid yet?"], &["When the count's right."], &["Is it close?", "Is it nearly right?"], &["It was. Then we had visitors.", "It's out by one. It's always out by one."]] },
    Topic { id: "lunch", frets: true, when: "", turns: &[&["I had a lunch somewhere.", "I've lost my lunch."], &["That was a hundred years ago.", "You haven't a stomach."], &["It was cheese. It'll keep."], &["It got up and left.", "I spoke to it. It's not coming back."]] },
    Topic { id: "hand", frets: true, when: "", turns: &[&["Is this my hand?", "Whose hand is this?"], &["Count the fingers."], &["Six."], &["Then it's two people's.", "Then put one back."]] },
    Topic { id: "gate", frets: false, when: "", turns: &[&["Did you lock the gate?", "Is that gate shut?"], &["You said leave it."], &["I said leave it shut."], &["I heard the first half.", "I left it. It's still there."]] },
    Topic { id: "tooth", frets: true, when: "", turns: &[&["I've found a tooth.", "There's a tooth here."], &["One of yours?", "Is it one of yours?"], &["It's gold."], &["Then it's one of mine.", "Mine. Definitely mine."]] },
    Topic { id: "sleep", frets: true, when: "", turns: &[&["Do you sleep, Nine?", "Are you ever asleep, Nine?"], &["I stop."], &["Is it nice?", "What's it like?"], &["Nobody's complained.", "Quiet. You're not in it."]] },
    Topic { id: "sword", frets: false, when: "friend.unarmed", turns: &[&["Where's your sword?", "You had a sword."], &["I lent it to someone."], &["Did you want to?", "Did he ask?"], &["He was in a hurry.", "He took the arm with it."]] },
    Topic { id: "foreman", frets: false, when: "", turns: &[&["The foreman's late.", "No sign of the foreman."], &["The foreman's dead.", "He's dead, Nine."], &["So are you. You're on time.", "That's no excuse."]] },
    Topic { id: "rat", frets: true, when: "", turns: &[&["There's a rat living in me.", "I've got a rat in."], &["Does it pay?", "Is it paying rent?"], &["It's warm."], &["Charge it more.", "Then you pay it."]] },
    Topic { id: "weather", frets: true, when: "", turns: &[&["What's up there now?", "What do they have upstairs?"], &["Weather."], &["I liked weather.", "I miss weather."], &["You complained the whole time.", "It didn't like you."]] },
    Topic { id: "last", frets: false, when: "you.died=fire", turns: &[&["The last one burned.", "That last one went up well."], &["I felt sorry for it."], &["Before, or after?", "When was that?"], &["During.", "It passed."]] },
    Topic { id: "tally", frets: true, when: "", turns: &[&["How many have come down?", "How many is that now?"], &["Down, or back up?"], &["Back up."], &["That's quicker to count.", "I've not needed the other hand."]] },
    Topic { id: "foot", frets: true, when: "me.wet me.legs=1", turns: &[&["My feet are wet.", "I've got wet feet."], &["You've one foot."], &["It's wet."], &["Then say foot.", "Then that's half as bad."]] },
    Topic { id: "song", frets: true, when: "", turns: &[&["I used to know a song.", "I've remembered a song."], &["No."], &["It had a chorus.", "It's only short."], &["Still no.", "I remember it too. No."]] },
    Topic { id: "dim", frets: true, when: "", turns: &[&["It's darker than it was.", "Has it got darker?"], &["Open your eyes.", "You're facing the wall."], &["I haven't any eyes, Nine."], &["Then it's the usual dark.", "Then don't complain."]] },
    Topic { id: "spell", frets: false, when: "", turns: &[&["They've spelled me wrong. On the wall.", "My name's wrong on that wall."], &["How do you spell Nine?"], &["With a nine."], &["That's what they did.", "It could be a six. You fell over."]] },
    Topic { id: "winter", frets: true, when: "", turns: &[&["Is it winter?", "Is it winter yet?"], &["It's downstairs."], &["Is that colder?", "Is that worse?"], &["It's longer.", "It's cheaper."]] },
    Topic { id: "holiday", frets: false, when: "", turns: &[&["I'm owed a holiday.", "I've a holiday coming."], &["Where would you go?", "Anywhere nice?"], &["The other corridor."], &["I've heard it's damp.", "Bring me something back."]] },
    Topic { id: "guard", frets: true, when: "", turns: &[&["What are we guarding?", "What's this we're guarding?"], &["The door."], &["What's behind it?", "And what's in there?"], &["The other side of the door.", "Two others. Guarding it from us."]] },
    Topic { id: "knee", frets: false, when: "", turns: &[&["My knee's gone.", "I'm short of a knee."], &["Where did you have it last?"], &["Under me.", "Halfway down the leg."], &["I'll look on the stairs.", "It'll turn up. They walk."]] },
    Topic { id: "dead", frets: true, when: "", turns: &[&["Are we the dead ones, Nine?", "Which of us are the dead ones?"], &["Look at them. Look at us."], &["They run about more.", "They do scream more."], &["There you are, then.", "They'll grow out of it."]] },
    Topic { id: "dust", frets: true, when: "", turns: &[&["Is this dust, or somebody?", "I think this dust is somebody."], &["Sweep it and see."], &["It's sweeping back."], &["Somebody, then.", "Say sorry to it."]] },
    Topic { id: "visit", frets: false, when: "you.runs>=2", turns: &[&["That one keeps coming back.", "It'll be back. It always is."], &["Perhaps it likes us."], &["It cut your leg off."], &["It was very careful about it.", "People show it differently."]] },
    Topic { id: "gems", frets: true, when: "you.gems>=3", turns: &[&["What do they do with the gems?", "Why do they want the gems?"], &["They take them upstairs."], &["And then?", "What for?"], &["Come back for more.", "I never got that far."]] },
];
