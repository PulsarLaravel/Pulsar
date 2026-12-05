use app::admin::{CarsResource, ReservationsResource};
use app::models::User;
use panel::permission::{self, Config, Mode};
use spatie_permission::TeamRole;

struct Fleet;

impl permission::Permissions for Fleet {
    type User = User;
    type Role = TeamRole;

    fn config() -> Config {
        Config::new()
    }
}

fn names_with(config: Config) -> Result<(), String> {
    let provider = panel::PanelServiceProvider::<User>::new()
        .resource::<CarsResource>()
        .permissions::<Fleet>();

    permission::check(&config, &provider.permission_names())
}

#[test]
fn names_cover_every_ability_and_action() {
    assert_eq!(
        permission::names::<CarsResource>(),
        [
            "view cars",
            "create cars",
            "update cars",
            "delete cars",
            "run take-out-of-rotation on cars"
        ]
    );
    assert!(permission::names::<ReservationsResource>().contains(&"run check-in on reservations".to_owned()));
}

#[test]
fn permissions_add_roles_and_permissions_to_the_generated_names() {
    let provider = panel::PanelServiceProvider::<User>::new()
        .resource::<CarsResource>()
        .permissions::<Fleet>();
    let names = provider.permission_names();

    for name in ["view cars", "view roles", "update roles", "delete permissions"] {
        assert!(names.contains(&name.to_owned()), "{names:?} lacks {name}");
    }
}

#[test]
fn code_roles_naming_unknown_permissions_are_rejected() {
    let error = names_with(Config::new().role("clerk", ["view cars", "fly cars"])).unwrap_err();

    assert_eq!(
        error,
        r#"panel: role "clerk" grants "fly cars", which is neither generated nor declared in permissions"#
    );
}

#[test]
fn declared_permissions_and_the_wildcard_are_accepted() {
    let config = Config::new()
        .permission("export cars")
        .role("clerk", ["view cars", "export cars"])
        .role("boss", ["*"])
        .mode(Mode::Code);

    assert_eq!(names_with(config), Ok(()));
}

#[test]
fn duplicate_code_roles_are_rejected() {
    let error = names_with(Config::new().role("clerk", ["view cars"]).role("clerk", ["view cars"])).unwrap_err();

    assert_eq!(error, r#"panel: two code roles use the name "clerk""#);
}
