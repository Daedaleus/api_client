use super::*;
use crate::environment::Variable;

fn environment(name: &str, parent: Option<&Environment>, values: &[(&str, &str)]) -> Environment {
    Environment {
        parent: parent.map(|parent| parent.id),
        variables: values
            .iter()
            .map(|(name, value)| Variable::plain(*name, *value))
            .collect(),
        ..Environment::new(name)
    }
}

/// Two stages with a customer each, and a member of the first.
fn stages() -> Vec<Environment> {
    let dev = environment("DEV", None, &[("url", "dev"), ("user", "nobody")]);
    let int = environment("INT", None, &[("url", "int")]);
    let member = environment("Member", Some(&dev), &[("user", "mia")]);
    let dev_customer = environment("Customer", Some(&dev), &[("user", "carl")]);
    let int_customer = environment("Customer", Some(&int), &[("user", "ines")]);
    vec![member, dev_customer, int_customer, dev, int]
}

#[test]
fn an_environment_is_layered_on_its_parents() {
    let all = stages();
    let names = |id| {
        layers(&all, id)
            .iter()
            .map(|environment| environment.name.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(all[1].id), ["DEV", "Customer"]);
    assert_eq!(names(all[3].id), ["DEV"]);
    assert_eq!(names(ItemId::new()), [""; 0]);
    assert_eq!(path(&all, all[2].id), "INT/Customer");
}

#[test]
fn missing_parents_and_circles_end_the_chain() {
    let mut all = stages();
    all[0].parent = Some(ItemId::new());
    assert_eq!(path(&all, all[0].id), "Member");

    // DEV belongs to its own customer.
    all[3].parent = Some(all[1].id);
    assert_eq!(path(&all, all[1].id), "DEV/Customer");
    assert_eq!(path(&all, all[3].id), "Customer/DEV");
}

#[test]
fn environments_are_found_by_path_or_unambiguous_name() {
    let all = stages();
    assert_eq!(find(&all, "INT/Customer"), Ok(&all[2]));
    assert_eq!(find(&all, "DEV / Customer"), Ok(&all[1]));
    assert_eq!(find(&all, "Member"), Ok(&all[0]));
    assert_eq!(find(&all, "DEV"), Ok(&all[3]));
    assert_eq!(find(&all, "PROD"), Err(NotFound::Unknown));
    assert_eq!(
        find(&all, "Customer"),
        Err(NotFound::Ambiguous(vec![
            "DEV/Customer".into(),
            "INT/Customer".into()
        ]))
    );
}

#[test]
fn an_environment_cannot_belong_to_itself_or_its_children() {
    let all = stages();
    let (customer, dev, int) = (all[1].id, all[3].id, all[4].id);
    assert!(can_belong_to(&all, customer, int));
    assert!(can_belong_to(&all, dev, int));
    assert!(!can_belong_to(&all, dev, dev));
    assert!(!can_belong_to(&all, dev, customer));
    assert!(!can_belong_to(&all, dev, ItemId::new()));
}

#[test]
fn a_flattened_environment_has_the_values_that_apply() {
    let mut all = stages();
    // Switched off: the parent's value stays.
    all[1].variables.push(Variable {
        enabled: false,
        ..Variable::plain("url", "off")
    });
    let flat = flattened(&all, all[1].id).unwrap();
    assert_eq!(flat.name, "DEV/Customer");
    assert_eq!(flat.parent, None);
    assert_eq!(
        flat.variables,
        [
            Variable::plain("url", "dev"),
            Variable::plain("user", "carl")
        ]
    );
    assert_eq!(flattened(&all, ItemId::new()), None);
}
