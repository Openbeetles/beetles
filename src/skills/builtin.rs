//! 随程序发布的只读技能；不从可写存储加载外部技能。
//! Read-only skills shipped with the program; writable storage is for learned skills.

const BUILTIN_SKILLS: &[(&str, &str)] = &[
    #[cfg(all(
        feature = "capability_office",
        not(any(target_arch = "xtensa", target_arch = "riscv32"))
    ))]
    (
        "office-suite-doctrine",
        include_str!("../../skills/office-suite-doctrine/runtime.md"),
    ),
];

/// 当前构建的内置静态技能名称。Built-in skill names for this build.
pub fn builtin_skill_names() -> impl Iterator<Item = &'static str> {
    BUILTIN_SKILLS.iter().map(|(name, _)| *name)
}

/// 返回程序内嵌的技能正文。Return the embedded skill content.
pub fn builtin_skill_content(name: &str) -> Option<&'static str> {
    BUILTIN_SKILLS
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, content)| *content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn office_skill_follows_compiled_office_tools() {
        let office_available = cfg!(all(
            feature = "capability_office",
            not(any(target_arch = "xtensa", target_arch = "riscv32"))
        ));
        assert_eq!(
            builtin_skill_names().any(|name| name == "office-suite-doctrine"),
            office_available
        );
        assert_eq!(
            builtin_skill_content("office-suite-doctrine").is_some(),
            office_available
        );
    }
}
