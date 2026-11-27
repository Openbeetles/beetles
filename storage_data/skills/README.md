# Learned skills / 学习技能存储

此目录仅存放运行时 skill 和能力原子。内置静态技能由
`src/skills/builtin.rs` 从 `skills/office-suite-doctrine/runtime.md` 编译进程序，
不依赖此目录中的副本，也不能通过可写存储覆盖。

This directory stores runtime skills and capability atoms only. Built-in static
skills are embedded from `skills/office-suite-doctrine/runtime.md` by
`src/skills/builtin.rs`; writable files cannot override them.

历史外部静态文件不再加载；升级不会删除已有学习数据。
Legacy external static files are no longer loaded. Upgrades do not delete learned data.
