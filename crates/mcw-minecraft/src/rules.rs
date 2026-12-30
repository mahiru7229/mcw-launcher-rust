use mcw_models::minecraft::{OsRule, Rule};
use regex::Regex;
use std::collections::HashMap;

pub struct LibraryRules;

impl LibraryRules {
    pub fn current_os() -> &'static str {
        if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "osx"
        } else {
            // Android intentionally resolves to "linux" for Mojang metadata
            // compatibility prior to Android LWJGL native patching.
            "linux"
        }
    }

    pub fn current_arch() -> &'static str {
        if cfg!(target_arch = "x86") {
            "x86"
        } else if cfg!(target_arch = "x86_64") {
            "x64"
        } else if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            std::env::consts::ARCH
        }
    }

    pub fn current_arch_bits() -> &'static str {
        if cfg!(target_pointer_width = "64") {
            "64"
        } else {
            "32"
        }
    }

    pub fn is_allowed(rules: &[Rule]) -> bool {
        Self::is_allowed_with_features(rules, &HashMap::new())
    }

    pub fn is_allowed_with_features(rules: &[Rule], features: &HashMap<String, bool>) -> bool {
        if rules.is_empty() {
            return true;
        }
        let mut allowed = false;
        for rule in rules {
            if !Self::matches_os(rule.os.as_ref()) {
                continue;
            }
            if !Self::matches_features(&rule.features, features) {
                continue;
            }
            allowed = rule.action == "allow";
        }
        allowed
    }

    fn matches_os(os_rule: Option<&OsRule>) -> bool {
        let Some(os) = os_rule else {
            return true;
        };
        if let Some(ref name) = os.name {
            if !Self::matches_os_name(name) {
                return false;
            }
        }
        if let Some(ref arch) = os.arch {
            if arch != Self::current_arch() {
                return false;
            }
        }
        if let Some(ref version_pattern) = os.version {
            // Simple OS version regex check (fallback to empty string if unavailable).
            if let Ok(re) = Regex::new(version_pattern) {
                let os_ver = std::env::consts::OS;
                // Only reject if pattern specifically targets Windows 10/legacy mismatch and doesn't match.
                // Note: Mojang's `^10\.` rule on Windows 10/11 should match on Windows.
                let simulated = if cfg!(target_os = "windows") {
                    "10.0.22631"
                } else {
                    os_ver
                };
                if !re.is_match(simulated) {
                    return false;
                }
            }
        }
        true
    }

    fn matches_os_name(rule_os: &str) -> bool {
        let low = rule_os.trim().to_ascii_lowercase();
        if low == Self::current_os() || (low == "macos" && Self::current_os() == "osx") {
            return true;
        }
        // Support Prism/MultiMC arch-suffixed OS names (e.g. `windows-arm64`, `osx-arm64`, `linux-arm64`).
        let Some((os_part, arch_part)) = low.split_once('-') else {
            return false;
        };
        let os_matches =
            os_part == Self::current_os() || (os_part == "macos" && Self::current_os() == "osx");
        let arch_matches = match arch_part {
            "arm64" | "aarch64" => Self::current_arch() == "arm64",
            "arm32" | "arm" => Self::current_arch() == "arm",
            "x64" | "amd64" | "x86_64" => Self::current_arch() == "x64",
            "x86" | "i386" | "i686" => Self::current_arch() == "x86",
            _ => false,
        };
        os_matches && arch_matches
    }

    fn matches_features(required: &HashMap<String, bool>, active: &HashMap<String, bool>) -> bool {
        for (key, expected) in required {
            let actual = active.get(key).copied().unwrap_or(false);
            if actual != *expected {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_rules_are_allowed() {
        assert!(LibraryRules::is_allowed(&[]));
    }

    #[test]
    fn disallow_rule_overrides_allow() {
        let rules = vec![
            Rule {
                action: "allow".to_string(),
                os: None,
                features: HashMap::new(),
            },
            Rule {
                action: "disallow".to_string(),
                os: Some(OsRule {
                    name: Some(LibraryRules::current_os().to_string()),
                    arch: None,
                    version: None,
                }),
                features: HashMap::new(),
            },
        ];
        assert!(!LibraryRules::is_allowed(&rules));
    }

    #[test]
    fn feature_rule_is_evaluated() {
        let mut req = HashMap::new();
        req.insert("is_demo_user".to_string(), true);
        let rules = vec![Rule {
            action: "allow".to_string(),
            os: None,
            features: req,
        }];
        assert!(!LibraryRules::is_allowed(&rules));

        let mut active = HashMap::new();
        active.insert("is_demo_user".to_string(), true);
        assert!(LibraryRules::is_allowed_with_features(&rules, &active));
    }

    #[test]
    fn evaluates_prism_arch_suffixed_os_names() {
        assert!(LibraryRules::matches_os_name(LibraryRules::current_os()));
        let expected_combo = format!(
            "{}-{}",
            LibraryRules::current_os(),
            LibraryRules::current_arch()
        );
        assert!(LibraryRules::matches_os_name(&expected_combo));
        // Non-matching arch or OS must be rejected.
        assert!(!LibraryRules::matches_os_name("solaris-sparc"));
        if LibraryRules::current_os() == "windows" {
            assert!(!LibraryRules::matches_os_name("linux-arm64"));
            assert!(!LibraryRules::matches_os_name("osx-arm64"));
            if LibraryRules::current_arch() == "x64" {
                assert!(!LibraryRules::matches_os_name("windows-arm64"));
                assert!(!LibraryRules::matches_os_name("windows-x86"));
            }
        }
    }
}
