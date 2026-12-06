use laravel::container::Inject;
use laravel::db::{self, col};
use spatie_permission::{Registrar, TeamRole};

use crate::admin::{FleetPermissions, assign_role};
use crate::models::User;
use crate::policies::SYSTEM_TEAM;

const VIEWER_PERMISSIONS: [&str; 6] = [
    "view vehicles",
    "view companies",
    "view drivers",
    "view locations",
    "view reservations",
    "view unavailabilities",
];

const ASSIGNMENTS: [(&str, &str, &str); 3] = [
    ("admin@fleet.test", SYSTEM_TEAM, "super-admin"),
    ("coordinator@acme.test", "1", "fleet-manager"),
    ("robert@acme.test", "1", "viewer"),
];

pub async fn seed_roles() -> laravel::Result<()> {
    for table in ["model_has_roles", "model_has_permissions"] {
        db::table(table).delete().await?;
    }
    db::table("roles").filter(col("team_id").is_not_null()).delete().await?;
    panel::permission::sync::<FleetPermissions>(&crate::panel().permission_names()).await?;

    let registrar: Inject<Registrar<TeamRole>> = laravel::resolve().await?;
    let viewer = registrar.create_role("viewer", "web", Some("1")).await?;
    registrar
        .role(&viewer)
        .await?
        .sync_permissions(VIEWER_PERMISSIONS)
        .await?;

    for (email, team, role) in ASSIGNMENTS {
        let user = User::query().filter(User::email.eq(email)).first_or_fail().await?;
        assign_role(&user, team, role).await?;
    }

    Ok(())
}
