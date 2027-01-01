//! iOS backend preference policy; no graphics API is initialized here.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(super) enum Selection { Default, Angle, Vulkan, Conflict, EnvironmentOverride, AngleMissing, VulkanMissing }
/// Conflicting legacy markers are ambiguous; the caller uses Metal with a warning.
/// An explicit WGPU_BACKEND remains authoritative, as before.
pub(super) fn select(wgpu_override:bool, angle:bool, vulkan:bool, angle_bundled:bool, vk_bundled:bool)->Selection {
 if wgpu_override { return Selection::EnvironmentOverride; }
 match (angle,vulkan) {
  (false,false)=>Selection::Default,
  (true,true)=>Selection::Conflict,
  (true,false) if angle_bundled=>Selection::Angle,
  (true,false)=>Selection::AngleMissing,
  (false,true) if vk_bundled=>Selection::Vulkan,
  (false,true)=>Selection::VulkanMissing,
 }
}
#[cfg(test)] mod tests {use super::*;
 #[test] fn default_is_metal(){assert_eq!(select(false,false,false,false,false),Selection::Default)}
 #[test] fn one_present_backend_selected(){assert_eq!(select(false,true,false,true,false),Selection::Angle);assert_eq!(select(false,false,true,false,true),Selection::Vulkan)}
 #[test] fn missing_framework_never_misrepresented(){assert_eq!(select(false,true,false,false,true),Selection::AngleMissing);assert_eq!(select(false,false,true,true,false),Selection::VulkanMissing)}
 #[test] fn ambiguous_markers_are_conflict(){for (a,v) in [(false,false),(true,false),(false,true),(true,true)] {assert_eq!(select(false,true,true,a,v),Selection::Conflict)}}
 #[test] fn env_remains_authoritative(){for (a,v) in [(false,false),(true,false),(false,true),(true,true)] {assert_eq!(select(true,a,v,false,false),Selection::EnvironmentOverride)}}
}
