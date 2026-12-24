//! Rumination (278218) under Forever's rules: a white swing of the hand that holds it that misses
//! can strike again at once with that hand, for its weapon damage on the melee special table.

use crate::contracts::prepared_v2::{Effect, SwingStrike};

use super::{melee::Hand, Agent, AuraRef, Fight, Side, SpellId, SpellResult, OUTCOME_MISS};

/// The bound trigger.
#[derive(Clone, Debug)]
pub(crate) struct MissStrikesAgain {
    pub(crate) chance: f64,
    /// Each spell's strike, by spellbook position: the white swings of the hands that hold the
    /// weapon.
    pub(crate) strikes: Vec<Option<SpellId>>,
}

/// Each spell's strike, of a character with that many spells.
pub(crate) fn strikes_by_spell(strikes: &[SwingStrike], spells: usize) -> Vec<Option<SpellId>> {
    let mut by_spell = vec![None; spells];
    for pair in strikes {
        if let Some(slot) = by_spell.get_mut(pair.swing) {
            *slot = Some(pair.strike);
        }
    }
    by_spell
}

impl<A: Agent> Fight<A> {
    pub(crate) fn bind_miss_strikes_again(&mut self, effect: &Effect) -> Result<(), String> {
        let Effect::MissStrikesAgain {
            proc_chance,
            main_hand_strike,
            off_hand_strike,
            strikes,
            ..
        } = effect
        else {
            return Ok(());
        };
        let spells = self.spells.len();
        let hands = [*main_hand_strike, *off_hand_strike];
        if strikes
            .iter()
            .any(|pair| !hands.contains(&Some(pair.strike)))
            || hands.into_iter().flatten().any(|strike| strike >= spells)
        {
            return Err("Rumination names a spell the player does not have".into());
        }
        self.miss_strikes_again = Some(MissStrikesAgain {
            chance: *proc_chance,
            strikes: strikes_by_spell(strikes, spells),
        });
        Ok(())
    }

    /// The trigger's handler, at once: a missed swing out of the recovery rolls, and a strike
    /// starts the recovery.
    pub(crate) fn miss_strikes_again_callback(
        &mut self,
        aura: AuraRef,
        spell: SpellId,
        result: &SpellResult,
    ) {
        if result.outcome & OUTCOME_MISS == 0 {
            return;
        }
        let bound = self
            .miss_strikes_again
            .as_ref()
            .expect("Rumination is bound");
        let (chance, Some(strike)) = (bound.chance, bound.strikes[spell]) else {
            return;
        };
        let icd = self.aura(aura).icd;
        if icd.is_some_and(|(timer, _)| self.timers[timer] > self.now)
            || self.random_for_aura(aura) > chance
        {
            return;
        }
        if let Some((timer, duration)) = icd {
            self.timers[timer] = self.now + duration;
        }
        self.cast(strike, result.target);
    }

    /// The strike: the hand's weapon damage, half of it in the off hand, on the special table.
    pub(crate) fn apply_strike_again(&mut self, spell: SpellId, target: Side, hand: Hand) {
        let attack_power = self.melee_attack_power_of(self.caster(spell));
        let base = match hand {
            Hand::Off => self.oh_weapon_damage(attack_power),
            _ => self.mh_weapon_damage(attack_power),
        };
        let outcome = super::melee::PhysicalOutcome::MeleeSpecialHitAndCrit { count: true };
        let result = self.calc_physical_damage(spell, target, base, outcome);
        self.deal_damage(spell, result, false);
    }
}
