# Skills

Beetle provides built-in static skills and runtime learned skills.

## Built-in static skills

Built-in content is read-only and ships with the executable or firmware. The current built-in skill is `office-suite-doctrine`, which guides office account status, configuration, and office tool use. It is included only in non-ESP builds with `capability_office`, matching the office tools. ESP builds and builds without office support currently have no applicable built-in static skills; runtime learning remains available. The configuration page supports viewing content, enabling, and disabling skills; the configuration API also supports ordering. Updating content requires a new program release.

External capability-package installation, URL imports, and manual skill creation, editing, and deletion are unsupported. External static content left in writable storage does not enter the built-in inventory or prompt.

## Runtime learned skills

Beetle accumulates procedural experience, recalls it for the current task, and governs its quality and usage feedback. Capability atoms further distill reusable capabilities from this learning process and remain supported.

Built-in activation and ordering do not disable runtime learning. Runtime skills and capability atoms use their own runtime governance surfaces rather than the built-in inventory.

See the [configuration API](config-api.md).
