//! Energetic Rod (18321) restores 48 mana on a successful Demonic Energy roll.
//! SpellAuraOptions 246697 states 100 with no rate or cooldown. EV-0239 measured
//! 2,831 procs on 49,105 eligible landings, at 2.05 procs per minute of cast time.
//! A harmful debuff can roll it too. The delayed Energize remains spell 1302191.

use serde_json::{json, Value};

use super::aura_helpers::{CallbackMask, HitOutcome, ProcTrigger};
use super::common_effects::SPELL_BATCH_WINDOW;
use super::env::Environment;
use super::export_items::{aura_named, harmful_spell_landings};
use super::resolve_proc::{chance, proc_trigger};
use super::shared_items::EffectSource;
use super::spelldata::must_find;

/// Energetic Rod.
pub(crate) const ENERGETIC_ROD: i32 = 18_321;

/// Demonic Energy, the equip aura, and the Energize it casts.
const DEMONIC_ENERGY: i32 = 1_302_190;
const DEMONIC_ENERGY_MANA: i32 = 1_302_191;
const ROD_PPM: f64 = 2.05;

/// The label the listener goes by: the item's name.
const ENERGETIC_ROD_LABEL: &str = "Energetic Rod";

/// The item effects of this module, applied under Forever's rules.
pub(crate) fn has_item_effect(item: i32) -> bool {
    item == ENERGETIC_ROD
}

/// Applies the equip effect of one of [`has_item_effect`]'s items, answering whether it is one.
pub(crate) fn apply_item(env: &mut Environment, item: i32) -> bool {
    match item {
        ENERGETIC_ROD => energetic_rod(env),
        _ => return false,
    }
    true
}

/// Energetic Rod: the listener on the item that restores mana when a harmful spell lands. A
/// wearer with no mana bar gains nothing, so the rod is a plain item and no listener is
/// registered.
fn energetic_rod(env: &mut Environment) {
    let unit = env.player;
    if !env.sim.unit(unit).mana_bar.enabled {
        return;
    }
    let source = EffectSource {
        id: ENERGETIC_ROD,
        is_enchant: false,
    };
    let mut listener = energetic_rod_listener(env);
    listener.action_id = source.action_id();
    source.register_trigger(env, &listener);
}

/// The rod's listener: Demonic Energy's row, heard on the landing of a spell.
fn energetic_rod_listener(env: &Environment) -> ProcTrigger {
    // The runtime prices the roll on landing, when the launch duration is known.
    let rate = [chance(1.0)];
    let mut listener = proc_trigger(&env.sim, Some(env.player), must_find(DEMONIC_ENERGY), &rate);
    listener.name = ENERGETIC_ROD_LABEL.to_string();
    // The landing of the spell, not its cast.
    listener.callback = CallbackMask::ON_SPELL_HIT_DEALT;
    listener.outcome = HitOutcome::LANDED;
    listener.require_damage_dealt = false;
    listener
}

/// The exported effects of this module's listeners the character wears.
pub(crate) fn export_effects(env: &Environment) -> Vec<Value> {
    let Some(aura) = aura_named(env, ENERGETIC_ROD_LABEL) else {
        return Vec::new();
    };
    let label = env.sim.aura(aura).label.clone();
    let listener = energetic_rod_listener(env);
    let chances: Vec<Value> = harmful_spell_landings(env, &listener, DEMONIC_ENERGY)
        .into_iter()
        .map(|spell| {
            // EV-0239 prices an area channel's initial landing per enemy at
            // one second. Ordinary casts use their runtime launch duration.
            let state = env.sim.spell(env.sim.unit(env.player).spellbook[spell]);
            let cap = if state.aoe_dot.is_some() {
                ROD_PPM / 60.0
            } else {
                1.0
            };
            json!({"spell": spell, "chance": cap})
        })
        .collect();
    let energize = must_find(DEMONIC_ENERGY_MANA).energize_effect();
    let level = env.sim.unit(env.player).level;
    vec![json!({
        "kind": "mana_proc", "trigger_aura": label, "rng_label": label,
        "chances": chances, "cast_time_ppm": ROD_PPM, "mana": energize.average(level),
        "metrics_action_id": json!({"spell_id": DEMONIC_ENERGY_MANA}),
        "delay_ns": SPELL_BATCH_WINDOW,
    })]
}
