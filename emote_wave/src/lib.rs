//! Emote Wave: hold a stick in the main hand and the arm waves.
//!
//! The pose is registered once (`register_arm_pose`), selected while the
//! player holds the stick (`get_arm_pose`), and animated per frame
//! (`arm_pose_transform`, asked only while the pose is selected).
use mod_api::{
    ArmPose, ArmPoseTransformEvent, ClientHost, CustomArmPose, GetArmPoseEvent, Hand, Hooks,
    Identifier, RegistrationContext, Registrar,
};
use std::sync::atomic::{AtomicU32, Ordering};

/// Frames of waving so far. The transformer is asked about once a frame
/// while the pose is selected, so the counter doubles as the clock; the
/// wave keeps its phase when the stick is put away and raised again.
static FRAMES: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
pub struct Mod {
    pose: std::sync::OnceLock<CustomArmPose>,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = self
            .pose
            .set(registrar.register_arm_pose("emote_wave:wave", false, false));
    }

    /// Select the wave while the player holds a stick in the main hand.
    fn get_arm_pose(
        &self,
        host: &dyn ClientHost,
        event: &mut GetArmPoseEvent<'_>,
    ) -> Option<ArmPose> {
        let Some(pose) = self.pose.get() else {
            return None;
        };
        if !matches!(event.hand, Hand::Main) {
            return None;
        }
        let stick = Identifier::parse("minecraft:stick").ok()?;
        let stick_key = host.item_key(&stick)?;
        if event.stack.item() != stick_key {
            return None;
        }
        Some(ArmPose::Custom(*pose))
    }

    /// The wave itself: the arm raised above the shoulder, the yaw swinging.
    /// Only the asked arm's angles are written; each unfilled component
    /// keeps the ordinary pose.
    fn arm_pose_transform(&self, _host: &dyn ClientHost, event: &mut ArmPoseTransformEvent<'_>) {
        let Some(pose) = self.pose.get() else {
            return;
        };
        if event.pose != *pose {
            return;
        }
        let t = FRAMES.fetch_add(1, Ordering::Relaxed) as f32 * 0.15;
        let swing = t.sin() * 0.55;
        if event.right_arm {
            event.angles.right = [-2.15, swing, 0.12];
        } else {
            event.angles.left = [-2.15, -swing, -0.12];
        }
    }
}
