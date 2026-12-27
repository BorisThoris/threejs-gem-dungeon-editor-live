//! Weapon-indexed save fields. Older saves have a shorter table with the same prefix.
use crate::pack::{In, Out, Pack, Shape};
use crate::Weapon;

const SLOTS: usize = Weapon::ALL.len();
pub(crate) const LEGACY: usize = Weapon::Caster as usize + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponSlots<T>([T; SLOTS]);

impl<T: Default> Default for WeaponSlots<T> {
    fn default() -> Self { Self(std::array::from_fn(|_| T::default())) }
}
impl<T> From<[T; SLOTS]> for WeaponSlots<T> {
    fn from(values: [T; SLOTS]) -> Self { Self(values) }
}
impl<T> std::ops::Deref for WeaponSlots<T> {
    type Target = [T; SLOTS];
    fn deref(&self) -> &Self::Target { &self.0 }
}
impl<T> std::ops::DerefMut for WeaponSlots<T> {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
}
impl<T> IntoIterator for WeaponSlots<T> {
    type Item = T;
    type IntoIter = std::array::IntoIter<T, SLOTS>;
    fn into_iter(self) -> Self::IntoIter { self.0.into_iter() }
}
impl<T: Pack + Default> Pack for WeaponSlots<T> {
    fn put(&self, out: &mut Out) { self.0.put(out); }
    fn get(input: &mut In) -> Option<Self> {
        if !input.before_ranged_arms { return <[T; SLOTS]>::get(input).map(Self); }
        let mut slots = Self::default();
        for slot in &mut slots.0[..LEGACY] { *slot = T::get(input)?; }
        Some(slots)
    }
    fn shape(shape: &mut Shape) {
        if shape.has_ranged_arms() { <[T; SLOTS]>::shape(shape); }
        else { <[T; LEGACY]>::shape(shape); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_weapon_slots_leave_the_crossbow_at_its_default() {
        let mut out = Out::default();
        let old = std::array::from_fn::<_, LEGACY, _>(|i| Some(i as u8));
        old.put(&mut out);
        7_u8.put(&mut out);
        let mut input = In::new(&out.0);
        input.before_ranged_arms = true;
        let slots = WeaponSlots::<Option<u8>>::get(&mut input).unwrap();
        assert_eq!(&slots[..LEGACY], &old);
        assert_eq!(slots[Weapon::Crossbow as usize], None);
        assert_eq!(u8::get(&mut input), Some(7));
        assert!(input.left.is_empty());
    }
}
