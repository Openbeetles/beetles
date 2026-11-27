//! 内置技能的只读内容与启停/排序设置。Built-in content and activation settings.

use crate::platform::http_server::api_contract;
use crate::platform::http_server::common::ApiResponse;
use crate::skills;
use serde::Deserialize;

use super::HandlerContext;

/// GET 成功时：单技能返回 text/plain，列表返回 JSON 字符串。
#[derive(Clone)]
pub enum SkillsGetResult {
    TextPlain(String),
    Json(String),
}

/// GET /api/skills：仅暴露程序内置静态技能。Runtime learning has its own operator surface.
pub fn get(ctx: &HandlerContext, name: Option<String>) -> Result<SkillsGetResult, ApiResponse> {
    if let Some(n) = name {
        let n = n.strip_suffix(".md").unwrap_or(&n);
        return match skills::builtin_skill_content(n) {
            Some(content) => Ok(SkillsGetResult::TextPlain(content.to_string())),
            None => Err(ApiResponse::err_404_key(api_contract::SKILL_NOT_FOUND)),
        };
    }
    let disabled = skills::get_disabled_skills(ctx.skill_meta_store.as_ref());
    let list: Vec<serde_json::Value> = skills::builtin_skill_names()
        .map(|name| {
            let enabled = !disabled.iter().any(|value| value == name);
            serde_json::json!({ "name": name, "enabled": enabled })
        })
        .collect();
    let order: Vec<String> = skills::get_ordered_enabled_skill_names(
        ctx.skill_meta_store.as_ref(),
        ctx.skill_storage.as_ref(),
    )
    .into_iter()
    .filter(|name| skills::builtin_skill_content(name).is_some())
    .collect();
    let payload = serde_json::json!({ "skills": list, "order": order });
    let body = serde_json::to_string(&payload)
        .map_err(|_| ApiResponse::err_500_key(api_contract::COMMON_OPERATION_FAILED))?;
    Ok(SkillsGetResult::Json(body))
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SkillSettings {
    Order(SkillOrder),
    Enabled(SkillEnabled),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillOrder {
    order: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillEnabled {
    name: String,
    enabled: bool,
}

/// POST /api/skills：仅允许内置技能启停和排序，不接受内容写入。
pub fn post(ctx: &HandlerContext, body: &str) -> ApiResponse {
    let settings = match serde_json::from_str::<SkillSettings>(body) {
        Ok(settings) => settings,
        Err(_) => return ApiResponse::err_400_key(api_contract::SKILL_ORDER_OR_ENABLED_REQUIRED),
    };
    let result = match settings {
        SkillSettings::Order(settings) => {
            if settings
                .order
                .iter()
                .any(|name| skills::builtin_skill_content(name).is_none())
            {
                return ApiResponse::err_400_key(api_contract::SKILL_NOT_FOUND);
            }
            skills::set_skills_order(ctx.skill_meta_store.as_ref(), &settings.order)
        }
        SkillSettings::Enabled(settings) => {
            if skills::builtin_skill_content(&settings.name).is_none() {
                return ApiResponse::err_404_key(api_contract::SKILL_NOT_FOUND);
            }
            skills::set_skill_enabled(
                ctx.skill_meta_store.as_ref(),
                &settings.name,
                settings.enabled,
            )
        }
    };
    match result {
        Ok(()) => {
            let _ = ctx.skill_prompt_cache.refresh();
            ApiResponse::ok_200_json(r#"{"ok":true}"#)
        }
        Err(error) => ApiResponse::err_400_key(api_contract::error_key(&error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_reject_content_including_mixed_activation_requests() {
        for body in [
            r#"{"name":"external","content":"injected"}"#,
            r#"{"name":"office-suite-doctrine","enabled":true,"content":"injected"}"#,
            r#"{"order":[],"content":"injected"}"#,
            r#"{"order":[],"name":"office-suite-doctrine","enabled":true}"#,
        ] {
            assert!(serde_json::from_str::<SkillSettings>(body).is_err());
        }
        assert!(serde_json::from_str::<SkillSettings>(
            r#"{"name":"office-suite-doctrine","enabled":false}"#
        )
        .is_ok());
        assert!(
            serde_json::from_str::<SkillSettings>(r#"{"order":["office-suite-doctrine"]}"#).is_ok()
        );
    }
}
