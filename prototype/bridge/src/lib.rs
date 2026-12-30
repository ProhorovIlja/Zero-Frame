//! Godot presentation boundary. The engine is not authoritative.
use godot::prelude::*;
use zero_frame_core::State;

#[derive(GodotClass)]
#[class(base=RefCounted)]
struct CombatBridge {
    base: Base<RefCounted>,
    state: State,
}

#[godot_api]
impl IRefCounted for CombatBridge {
    fn init(base: Base<RefCounted>) -> Self {
        Self { base, state: State::default() }
    }
}

#[godot_api]
impl CombatBridge {
    #[func]
    fn step(&mut self, p1: i64, p2: i64) {
        self.state.step([p1 as u8, p2 as u8]);
    }

    #[func]
    fn reset(&mut self) { self.state.reset(); }

    // Fixed field order: tick, remaining, then each fighter's x/y/hp/attack age/facing.
    #[func]
    fn snapshot(&self) -> PackedInt32Array {
        let mut values = vec![self.state.tick as i32, self.state.remaining as i32];
        for f in self.state.fighters {
            values.extend([f.x, f.y, i32::from(f.health), i32::from(f.age), i32::from(f.facing)]);
        }
        PackedInt32Array::from(values.as_slice())
    }
}

struct ZeroFrameExtension;
#[gdextension]
unsafe impl ExtensionLibrary for ZeroFrameExtension {}
