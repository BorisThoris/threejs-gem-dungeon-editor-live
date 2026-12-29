//! The arms beside the open satchel. A mouse can choose either hand from the name or use the marked buttons. A pad lights the buttons.

use super::*;

/// The numbers of the buttons here among the places a pad can light. They come after those of the satchel.
const BEFORE: Id = LEAVE as Id + 1;
const AFTER: Id = BEFORE + 1;
const SHOW: Id = BEFORE + 2;
const SHEATH: Id = BEFORE + 3;
const ROWS: Id = BEFORE + 4;
/// Left, back and right.
const A_ROW: Id = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Arm(Weapon, LoadSlot), Support(Support, Hand), Sheath, Page(usize), Show,
}

impl Choice {
    fn apply(self, pack: &mut GroundPack, acts: &mut Vec<Action>) {
        acts.push(match self {
            Self::Page(page) => { pack.arm_page = page; return; }
            Self::Show => { pack.show_arms = !pack.show_arms; return; }
            Self::Arm(weapon, LoadSlot::Left) => Action::AssignLoadout(Hand::Left, weapon),
            Self::Arm(weapon, LoadSlot::Back) => Action::AssignBack(weapon),
            Self::Arm(weapon, LoadSlot::Right) => Action::AssignLoadout(Hand::Right, weapon),
            Self::Support(of, hand) => Action::ReadySupport(hand, of),
            Self::Sheath => Action::SheathLoadout,
        });
    }
}

pub(super) fn draw(pack: &mut GroundPack, ctx: &Ctx, w: &World, art: &crate::art::Art, pen: &mut Pen,
    acts: &mut Vec<Action>, y: f32, ready: bool) -> bool
{
    let p = &w.player;
    let touch = ctx.device == Device::Touch;
    let row = if touch { 30. } else { 20. };
    let width = (ctx.w * 0.31).clamp(146., 190.);
    let button = if touch { 28. } else { 22. };
    let head = r(7., y, width, row);
    let (weight, burdened) = crate::armory::load_words(p, w.arm_on_floor());
    pen.nine(Nine::Tag, head, WHITE);
    pen.line(head.pad(6., 0.), Al::Left, &weight, if burdened { ORANGE } else { DIM }, On::Shade);
    let mut title = r(head.x, head.bottom() + 3., width, row);
    let mut at = r(head.x, title.bottom() + 2., width, row);
    let mut primary = None;
    let mut picked = None;
    let mut named = None;
    let mut secondary = None;
    let pad = ctx.device == Device::Pad;
    let free = ready && pack.held.is_none();
    let pointer = ctx.press.pointer.filter(|_| free && !pad);
    let mut lights = pack.lights.as_mut().filter(|_| free && pad);
    let attached = pack.bag.and_then(|id| w.satchel_arm(id));
    let grounded = w.arm_on_floor();
    let mut button_at = |pen: &mut Pen, at: R, text: &str, id: Id, choice, marked| {
        let hit = lights.as_mut().map(|n| n.item(id, at, None)).unwrap_or_default();
        let over = hit.on || pointer.is_some_and(|q| at.has(q));
        if over { primary = Some(choice); }
        if hit.go { picked = Some(choice); }
        pen.nine(if over || marked { Nine::ButtonOn } else { Nine::Button }, at, WHITE);
        // What is in that hand already looks pressed, so the lit one has a frame as well.
        if hit.on { pen.nine(Nine::Focus, at.inset(-1.), WHITE); }
        pen.line(at, Al::Mid, text, if marked { GOLD } else { PALE }, On::Shade);
    };

    let show = !touch || pack.show_arms;
    if show {
        #[derive(Clone, Copy)]
        enum Row { Arm(Weapon), Support(Support) }
        let support = [Support::Shield, Support::Torch].into_iter().filter(|of| Hand::ALL.into_iter().any(|side| {
            if *of == Support::Shield { p.gear.shield_in(side).is_some() } else { p.gear.torch_in(side).is_some() }
        }));
        let arms = p.weapons.iter().copied().filter(|&arm| Some(arm) != grounded || Some(arm) == attached);
        let all: Vec<_> = arms.map(Row::Arm).chain(support.map(Row::Support)).collect();
        let rows = ((ctx.h - crate::strip(ctx.w) - 25. - at.y) / (row + 2.) - 1.).floor().max(1.) as usize;
        let pages = all.len().div_ceil(rows).max(1);
        let page = pack.arm_page.min(pages - 1);
        if pages > 1 {
            let right = title.foot_right(button);
            let left = title.left(button);
            button_at(pen, left.inset(1.), "<", BEFORE, Choice::Page((page + pages - 1) % pages), false);
            button_at(pen, right.inset(1.), ">", AFTER, Choice::Page((page + 1) % pages), false);
        }
        let caption = if pages > 1 { format!("Arms {}/{}", page + 1, pages) }
            else if touch { "Hide weapons".into() } else if pad { "Pick left, back or right".into() } else { "Left / right click to equip".into() };
        if touch { button_at(pen, title, &caption, SHOW, Choice::Show, false); } else {
            pen.nine(Nine::Tag, title, WHITE);
            pen.line(title.pad(6., 0.), Al::Left, &caption, DIM, On::Shade);
        }
        for item in all.iter().skip(page * rows).take(rows) {
            pen.nine(Nine::Slot, at, WHITE);
            // By what it is and not by its row, so that the light stays on it when the rack changes.
            let id = ROWS + A_ROW * match *item { Row::Arm(weapon) => weapon as Id, Row::Support(of) => Weapon::ALL.len() as Id + of as Id };
            let mut name = at;
            let right = name.foot_right(button);
            let back = if matches!(item, Row::Arm(arm) if p.fits_back(*arm)) { Some(name.foot_right(button)) } else { None };
            let left = name.foot_right(button);
            let (left_choice, right_choice) = match *item {
                Row::Arm(weapon) => {
                    let shown = p.loot.get(weapon);
                    let icon = name.left(23.);
                    let has_name = pointer.is_some_and(|q| name.has(q) || icon.has(q));
                    if has_name && !touch {
                        named = Some(Choice::Arm(weapon, LoadSlot::Left));
                        secondary = Some(Choice::Arm(weapon, LoadSlot::Right));
                    }
                    pen.whole(art.held(&p.gear, weapon), icon.inset(1.), crate::armory::tint(shown, WHITE));
                    let words = shown.map_or_else(|| p.gear.info(weapon).name.to_string(), |made| made.name(weapon));
                    let base = p.gear.info(weapon).name;
                    let last = base.split_whitespace().last().unwrap_or(base);
                    let words = [&*words, base, last].into_iter().find(|s| pen.width(s) <= name.w - 6.);
                    if let Some(words) = words { pen.line(name.pad(3., 0.), Al::Left, words, shown.map_or(TEXT, |m| crate::armory::grade(m).0), On::Shade); }
                    if let Some((c, marks)) = shown.map(crate::armory::grade) {
                        for j in 0..marks { pen.rect(r(name.x + 3. + j as f32 * 5., name.bottom() - 3., 4., 1.), c); }
                    }
                    if let Some(back) = back {
                        button_at(pen, back.inset(1.), "B", id + 1, Choice::Arm(weapon, LoadSlot::Back), p.loadout_weapon(LoadSlot::Back) == Some(weapon));
                    }
                    (Choice::Arm(weapon, LoadSlot::Left), Choice::Arm(weapon, LoadSlot::Right))
                }
                Row::Support(of) => {
                    pen.line(name.pad(6., 0.), Al::Left, if of == Support::Shield { "Shield" } else { "Torch" }, TEXT, On::Shade);
                    let choices = (Choice::Support(of, Hand::Left), Choice::Support(of, Hand::Right));
                    if !touch && pointer.is_some_and(|q| name.has(q)) {
                        named = Some(choices.0);
                        secondary = Some(choices.1);
                    }
                    choices
                }
            };
            let marked = |choice| match choice { Choice::Arm(arm, slot) => p.loadout_weapon(slot) == Some(arm), _ => false };
            button_at(pen, left.inset(1.), "L", id, left_choice, marked(left_choice));
            button_at(pen, right.inset(1.), "R", id + 2, right_choice, marked(right_choice));
            at.y += row + 2.;
        }
        button_at(pen, at, "Stow weapons", SHEATH, Choice::Sheath, p.unarmed());
    } else { button_at(pen, title, "Show weapons", SHOW, Choice::Show, false); }
    let primary = primary.or(named);
    if let Some(choice) = picked { choice.apply(pack, acts); }
    let press = &ctx.press;
    if press.down_now { pack.arm_pressed = primary; }
    if press.secondary_down { pack.other_pressed = secondary; }
    if press.up_now && let Some(choice) = primary.filter(|&c| pack.arm_pressed == Some(c)) { choice.apply(pack, acts); }
    if press.secondary_up && let Some(choice) = secondary.filter(|&c| pack.other_pressed == Some(c)) { choice.apply(pack, acts); }
    if !press.held || press.up_now { pack.arm_pressed = None; }
    if !press.secondary_held || press.secondary_up { pack.other_pressed = None; }
    !pad && ctx.press.pointer.is_some_and(|q| r(head.x, head.y, width, (if show { at.bottom() } else { title.bottom() }) - head.y).has(q))
}
