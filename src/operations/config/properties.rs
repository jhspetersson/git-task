use crate::property::PropertyManager;
use crate::util::{error_message, read_from_pipe, success_message};

pub(crate) fn task_config_properties_add(name: String, value_type: String, color: String, style: Option<String>, enum_values: Option<Vec<String>>, cond_format: Option<Vec<String>>) -> bool {
    let mut prop_manager = PropertyManager::new();
    match prop_manager.add_property(name.clone(), value_type, color, style, enum_values, cond_format) {
        Ok(_) => success_message(format!("Property {name} has been added")),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

pub(crate) fn task_config_properties_delete(name: String, force: bool) -> bool {
    let mut prop_manager = PropertyManager::new();

    if !force {
        if let Ok(tasks) = gittask::list_tasks() {
            let task_exists = tasks.iter().any(|task| task.has_property(&name));
            if task_exists {
                return error_message("Can't delete a property, some tasks still have it. Use --force option to override.".to_string());
            }
        }
    }

    match prop_manager.delete_property(&name) {
        Ok(_) => success_message(format!("Property {name} has been deleted")),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

pub(crate) fn task_config_properties_get(name: String, param: String) -> bool {
    let prop_manager = PropertyManager::new();
    match prop_manager.get_parameter(&name, &param) {
        Some(value) => success_message(value),
        None => error_message(format!("Unknown property {name} or parameter: {param}"))
    }
}

pub(crate) fn task_config_properties_set(name: String, param: String, value: String) -> bool {
    let mut prop_manager = PropertyManager::new();
    let renaming = param.as_str() == "name" && value != name;

    // Tasks are read before the configuration changes, so that a rename which would
    // overwrite task data is refused without touching anything.
    let tasks_to_rename = if renaming {
        match tasks_with_renamed_property(&name, &value) {
            Ok(tasks) => tasks,
            Err(e) => return error_message(format!("ERROR: {e}")),
        }
    } else {
        vec![]
    };

    match prop_manager.set_parameter(&name, &param, &value) {
        Ok(_) => {
            println!("{name} {param} has been updated");

            match gittask::update_tasks(tasks_to_rename) {
                Ok(updated) => {
                    for task in updated {
                        println!("Task ID {} updated", task.get_id().unwrap_or_default());
                    }
                    true
                },
                Err(e) => error_message(format!("ERROR: {e}")),
            }
        },
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

/// The tasks holding property `from`, with it moved to `to`. Fails when a task already
/// holds `to`, whose value the rename would overwrite.
fn tasks_with_renamed_property(from: &str, to: &str) -> Result<Vec<gittask::Task>, String> {
    let mut renamed = vec![];
    for mut task in gittask::list_tasks()? {
        let Some(value) = task.get_property(from).cloned() else {
            continue;
        };
        if task.has_property(to) {
            return Err(format!("Task ID {} already has a property `{to}`, `{from}` can't be renamed to it", task.get_id().unwrap_or_default()));
        }
        task.set_property(to, &value);
        task.delete_property(from);
        renamed.push(task);
    }
    Ok(renamed)
}

pub(crate) fn task_config_properties_list() -> bool {
    let prop_manager = PropertyManager::new();
    println!("Name\tValue type\tColor\tStyle\tEnum values");
    prop_manager.get_properties().iter().for_each(|property| {
        let enums = match property.get_enum_values() {
            Some(enum_values) => {
                enum_values.iter()
                    .map(|saved_enum| saved_enum.get_name().to_string() + "," + saved_enum.get_color() + (if saved_enum.get_style().is_some() { "," } else { "" }) + saved_enum.get_style().unwrap_or_else(|| ""))
                    .collect::<Vec<_>>()
                    .join(";")
            },
            None => String::new()
        };
        println!("{}\t{}\t{}\t{}\t{}", property.get_name(), property.get_value_type(), property.get_color(), property.get_style().unwrap_or_else(|| ""), enums);
    });
    true
}

pub(crate) fn task_config_properties_import() -> bool {
    if let Some(input) = read_from_pipe() {
        match PropertyManager::parse_properties(input) {
            Ok(statuses) => {
                let mut prop_manager = PropertyManager::new();
                match prop_manager.set_properties(statuses) {
                    Ok(_) => success_message("Import successful".to_string()),
                    Err(e) => error_message(format!("ERROR: {e}"))
                }
            },
            Err(e) => error_message(e)
        }
    } else {
        error_message("Can't read from pipe".to_string())
    }
}

pub(crate) fn task_config_properties_export(pretty: bool) -> bool {
    let prop_manager = PropertyManager::new();
    let func = if pretty { serde_json::to_string_pretty } else { serde_json::to_string };

    if let Ok(result) = func(&prop_manager.get_properties()) {
        success_message(result)
    } else {
        error_message("ERROR serializing property list".to_string())
    }
}

pub(crate) fn task_config_properties_reset() -> bool {
    let mut prop_manager = PropertyManager::new();
    match prop_manager.set_defaults() {
        Ok(_) => success_message("Properties have been reset".to_string()),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

pub(crate) fn task_config_properties_enum_list(name: String) -> bool {
    let prop_manager = PropertyManager::new();
    let property = prop_manager.get_properties().iter().find(|saved_prop| saved_prop.get_name() == name);
    match property {
        Some(property) => {
            match property.get_enum_values() {
                Some(enum_values) => {
                    for enum_value in enum_values {
                        println!("{} {} {}", enum_value.get_name(), enum_value.get_color(), enum_value.get_style().unwrap_or_else(|| ""));
                    }
                    true
                },
                None => error_message("Property has no enum values".to_string())
            }
        },
        None => error_message("Property not found".to_string())
    }
}

pub(crate) fn task_config_properties_enum_add(name: String, enum_value_name: String, enum_value_color: String, enum_value_style: Option<String>) -> bool {
    let mut prop_manager = PropertyManager::new();
    match prop_manager.add_enum_property(name, enum_value_name, enum_value_color, enum_value_style) {
        Ok(_) => success_message("Property enum has been added".to_string()),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

pub(crate) fn task_config_properties_enum_get(property: String, enum_value_name: String, parameter: String) -> bool {
    let prop_manager = PropertyManager::new();
    match prop_manager.get_enum_parameter(property, enum_value_name, parameter) {
        Ok(s) => success_message(s),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

pub(crate) fn task_config_properties_enum_set(name: String, enum_value_name: String, enum_value_color: String, enum_value_style: Option<String>) -> bool {
    let mut prop_manager = PropertyManager::new();
    match prop_manager.set_enum_property(name, enum_value_name, enum_value_color, enum_value_style) {
        Ok(_) => success_message("Property enum has been updated".to_string()),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

pub(crate) fn task_config_properties_enum_delete(name: String, enum_value_name: String) -> bool {
    let mut prop_manager = PropertyManager::new();
    match prop_manager.delete_enum_property(name, enum_value_name) {
        Ok(_) => success_message("Property enum has been deleted".to_string()),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

pub(crate) fn task_config_properties_cond_format_list(name: String) -> bool {
    let prop_manager = PropertyManager::new();
    let property = prop_manager.get_properties().iter().find(|saved_prop| saved_prop.get_name() == name);
    match property {
        Some(property) => {
            match property.get_cond_format() {
                Some(cond_format) => {
                    for cond_format_value in cond_format {
                        println!("{} {} {}", cond_format_value.get_condition(), cond_format_value.get_color(), cond_format_value.get_style().unwrap_or_else(|| ""));
                    }
                    true
                },
                None => error_message("Property has no conditional formatting".to_string())
            }
        },
        None => error_message("Property not found".to_string())
    }
}

pub(crate) fn task_config_properties_cond_format_add(name: String, cond_format_expr: String, cond_format_color: String, cond_format_style: Option<String>) -> bool {
    let mut prop_manager = PropertyManager::new();
    match prop_manager.add_cond_format(name, cond_format_expr, cond_format_color, cond_format_style) {
        Ok(_) => success_message("Property conditional formatting has been added".to_string()),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

pub(crate) fn task_config_properties_cond_format_clear(name: String) -> bool {
    let mut prop_manager = PropertyManager::new();
    match prop_manager.clear_cond_format(name) {
        Ok(_) => success_message("Property conditional formatting has been cleared".to_string()),
        Err(e) => error_message(format!("ERROR: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task_with(props: &[(&str, &str)]) -> String {
        let mut task = gittask::Task::new("Test".to_string(), "desc".to_string(), "OPEN".to_string()).unwrap();
        for (name, value) in props {
            task.set_property(name, value);
        }
        gittask::create_task(task).unwrap().get_id().unwrap()
    }

    fn tasks_commit(repo: &gittask::testing::TestRepo) -> git2::Oid {
        let repo = git2::Repository::open(repo.path()).unwrap();
        repo.find_reference(&gittask::get_ref_path()).unwrap().target().unwrap()
    }

    #[test]
    fn test_built_in_properties_cannot_be_renamed() {
        let _repo = gittask::testing::TestRepo::new();
        let id = task_with(&[]);

        for built_in in ["name", "description", "created", "author", "id"] {
            assert!(!task_config_properties_set(built_in.to_string(), "name".to_string(), "renamed".to_string()), "{built_in} must not be renamed");
        }

        let task = gittask::find_task(&id).unwrap().unwrap();
        assert_eq!(task.get_property("name").unwrap(), "Test", "tasks must keep their name");
        assert!(!task.has_property("renamed"));
        assert!(PropertyManager::new().get_parameter("name", "name").is_some(), "the configuration must stay untouched");
    }

    #[test]
    fn test_built_in_properties_can_still_be_restyled() {
        let _repo = gittask::testing::TestRepo::new();
        assert!(task_config_properties_set("name".to_string(), "color".to_string(), "Red".to_string()));
        assert!(task_config_properties_set("name".to_string(), "name".to_string(), "name".to_string()), "renaming to the same name is a no-op");
    }

    #[test]
    fn test_property_cannot_be_renamed_to_a_built_in_name() {
        let _repo = gittask::testing::TestRepo::new();
        let id = task_with(&[("priority", "high")]);
        assert!(task_config_properties_add("priority".to_string(), "string".to_string(), "Red".to_string(), None, None, None));

        for target in ["status", "name", "Status", "labels", "id", "project_id", " "] {
            assert!(!task_config_properties_set("priority".to_string(), "name".to_string(), target.to_string()), "{target:?} must be refused as a new name");
        }

        let task = gittask::find_task(&id).unwrap().unwrap();
        assert_eq!(task.get_property("status").unwrap(), "OPEN", "the status must not be overwritten");
        assert_eq!(task.get_property("priority").unwrap(), "high");
    }

    #[test]
    fn test_rename_property_updates_tasks_in_a_single_commit() {
        let repo = gittask::testing::TestRepo::new();
        let first = task_with(&[("priority", "high")]);
        let second = task_with(&[("priority", "low")]);
        let untouched = task_with(&[]);
        assert!(task_config_properties_add("priority".to_string(), "string".to_string(), "Red".to_string(), None, None, None));
        let before = tasks_commit(&repo);

        assert!(task_config_properties_set("priority".to_string(), "name".to_string(), "prio".to_string()));

        for (id, value) in [(&first, "high"), (&second, "low")] {
            let task = gittask::find_task(id).unwrap().unwrap();
            assert_eq!(task.get_property("prio").unwrap(), value);
            assert!(!task.has_property("priority"));
        }
        assert!(!gittask::find_task(&untouched).unwrap().unwrap().has_property("prio"));
        let git_repo = git2::Repository::open(repo.path()).unwrap();
        let after = git_repo.find_commit(tasks_commit(&repo)).unwrap();
        assert_eq!(after.parent_id(0).unwrap(), before, "all tasks must be renamed in one commit");
    }

    #[test]
    fn test_rename_property_refuses_to_overwrite_an_existing_task_property() {
        let repo = gittask::testing::TestRepo::new();
        let id = task_with(&[("priority", "high"), ("prio", "keep me")]);
        assert!(task_config_properties_add("priority".to_string(), "string".to_string(), "Red".to_string(), None, None, None));
        let before = tasks_commit(&repo);

        assert!(!task_config_properties_set("priority".to_string(), "name".to_string(), "prio".to_string()));

        let task = gittask::find_task(&id).unwrap().unwrap();
        assert_eq!(task.get_property("prio").unwrap(), "keep me");
        assert_eq!(task.get_property("priority").unwrap(), "high");
        assert_eq!(tasks_commit(&repo), before, "nothing must be written");
        assert!(PropertyManager::new().get_parameter("priority", "name").is_some(), "the configuration must stay untouched");
    }

    #[test]
    fn test_rename_property_to_same_name_preserves_task_data() {
        let _repo = gittask::testing::TestRepo::new();
        // Create a task with a custom property
        let mut task = gittask::Task::new("Test".to_string(), "desc".to_string(), "OPEN".to_string()).unwrap();
        task.set_property("priority", "high");
        let create_result = gittask::create_task(task);
        assert!(create_result.is_ok());
        let task = create_result.unwrap();
        let task_id = task.get_id().unwrap();

        // Simulate what task_config_properties_set does when param == "name"
        let name = "priority".to_string();
        let value = "priority".to_string();
        if name != value {
            if let Ok(tasks) = gittask::list_tasks() {
                for mut task in tasks {
                    if task.has_property(&name) {
                        let task_prop_value = task.get_property(&name).unwrap().clone();
                        task.set_property(&value, &task_prop_value);
                        task.delete_property(&name);
                        let _ = gittask::update_task(task);
                    }
                }
            }
        }

        let updated_task = gittask::find_task(&task_id).unwrap().unwrap();
        assert!(updated_task.has_property("priority"), "Property should still exist after renaming to the same name");
        assert_eq!(updated_task.get_property("priority").unwrap(), "high");

        let _ = gittask::delete_tasks(&[&task_id]);
    }
}