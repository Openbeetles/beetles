//! 内置技能来自程序，运行时技能与能力原子保存在 storage root/skills。
//! Built-ins come from the binary; learned skills and atoms use storage root/skills.

use crate::error::{Error, Result};
use crate::platform::abstraction::SkillStorage;
use crate::skills::{
    builtin_skill_content, builtin_skill_names, is_capability_atom_name, is_runtime_skill_name,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use super::{list_dir, read_file_to_vec, remove_file, state_path_join, write_file};

const SKILLS_SUBDIR: &str = "skills";
const SKILL_CACHE_MAX_FILES: usize = 64;

fn skills_dir() -> PathBuf {
    state_path_join(SKILLS_SUBDIR)
}

fn is_learned_skill_name(name: &str) -> bool {
    !name.contains("..")
        && !name.contains(['/', '\\'])
        && (is_runtime_skill_name(name) || is_capability_atom_name(name))
}

fn ensure_learned_skill_name(name: &str) -> Result<()> {
    if is_learned_skill_name(name) {
        Ok(())
    } else {
        Err(Error::config(
            "skill_storage",
            "only learned skills and capability atoms are writable",
        ))
    }
}

/// storage 上的 skills 目录存储；list_names 返回不含 .md 的名称。
pub struct StorageSkillStorage;

#[derive(Default)]
struct SkillStorageCache {
    list_loaded: bool,
    names: Vec<String>,
    files: std::collections::HashMap<String, Vec<u8>>,
}

/// 进程内技能缓存：将高频 prompt/runtime skill 读取从 storage 热路径移出。
pub struct CachedSkillStorage {
    inner: Arc<dyn SkillStorage + Send + Sync>,
    cache: Mutex<SkillStorageCache>,
}

impl CachedSkillStorage {
    pub fn wrap(inner: Arc<dyn SkillStorage + Send + Sync>) -> Arc<dyn SkillStorage + Send + Sync> {
        Arc::new(Self {
            inner,
            cache: Mutex::new(SkillStorageCache::default()),
        }) as Arc<dyn SkillStorage + Send + Sync>
    }

    fn cache_file(cache: &mut SkillStorageCache, name: &str, content: &[u8]) {
        if !cache.files.contains_key(name) && cache.files.len() >= SKILL_CACHE_MAX_FILES {
            cache.files.clear();
        }
        cache.files.insert(name.to_string(), content.to_vec());
    }
}

impl SkillStorage for StorageSkillStorage {
    fn list_names(&self) -> Result<Vec<String>> {
        let dir = skills_dir();
        let names = match list_dir(&dir) {
            Ok(names) => names,
            Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
                Vec::new()
            }
            Err(error) => return Err(error),
        };
        let mut out: Vec<String> = names
            .into_iter()
            .filter(|n| n.ends_with(".md"))
            .map(|n| n.trim_end_matches(".md").to_string())
            .filter(|name| is_learned_skill_name(name))
            .collect();
        out.extend(builtin_skill_names().map(str::to_string));
        Ok(out)
    }

    fn read(&self, name: &str) -> Result<Vec<u8>> {
        if let Some(content) = builtin_skill_content(name) {
            return Ok(content.as_bytes().to_vec());
        }
        ensure_learned_skill_name(name)?;
        let mut path = skills_dir();
        path.push(format!("{}.md", name));
        read_file_to_vec(&path)
    }

    fn write(&self, name: &str, content: &[u8]) -> Result<()> {
        ensure_learned_skill_name(name)?;
        let mut path = skills_dir();
        path.push(format!("{}.md", name));
        write_file(&path, content)
    }

    fn remove(&self, name: &str) -> Result<()> {
        ensure_learned_skill_name(name)?;
        let mut path = skills_dir();
        path.push(format!("{}.md", name));
        remove_file(&path)
    }
}

impl SkillStorage for CachedSkillStorage {
    fn list_names(&self) -> Result<Vec<String>> {
        {
            let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if cache.list_loaded {
                return Ok(cache.names.clone());
            }
        }
        let names = self.inner.list_names()?;
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.list_loaded = true;
        cache.names = names.clone();
        Ok(names)
    }

    fn read(&self, name: &str) -> Result<Vec<u8>> {
        {
            let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(content) = cache.files.get(name) {
                return Ok(content.clone());
            }
        }
        let content = self.inner.read(name)?;
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        Self::cache_file(&mut cache, name, &content);
        Ok(content)
    }

    fn write(&self, name: &str, content: &[u8]) -> Result<()> {
        self.inner.write(name, content)?;
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.list_loaded && !cache.names.iter().any(|candidate| candidate == name) {
            cache.names.push(name.to_string());
        }
        Self::cache_file(&mut cache, name, content);
        Ok(())
    }

    fn remove(&self, name: &str) -> Result<()> {
        self.inner.remove(name)?;
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.files.remove(name);
        if cache.list_loaded {
            cache.names.retain(|candidate| candidate != name);
        }
        Ok(())
    }
}

/// 默认 skill 存储的 Arc，供跨线程使用。步骤 4 过渡；步骤 5 后 main 改用 platform.skill_storage()。
pub fn default_skill_storage_arc() -> std::sync::Arc<dyn SkillStorage + Send + Sync> {
    CachedSkillStorage::wrap(Arc::new(StorageSkillStorage))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_content_is_available_without_mutable_storage_and_cannot_be_changed() {
        let storage = StorageSkillStorage;
        for name in builtin_skill_names() {
            assert_eq!(
                storage.read(name).unwrap(),
                builtin_skill_content(name).unwrap().as_bytes()
            );
            assert!(storage.write(name, b"override").is_err());
            assert!(storage.remove(name).is_err());
        }
    }

    #[test]
    fn external_static_files_are_not_supported_but_learning_names_are() {
        let storage = StorageSkillStorage;
        for name in [
            "external",
            "README",
            "runtime_skill__../external",
            "capability_atom__a/b",
        ] {
            assert!(!is_learned_skill_name(name));
            assert!(storage.read(name).is_err());
            assert!(storage.write(name, b"external").is_err());
            assert!(storage.remove(name).is_err());
        }
        assert!(is_learned_skill_name("runtime_skill__serial_framing"));
        assert!(is_learned_skill_name("capability_atom__serial_framing"));
    }
}
