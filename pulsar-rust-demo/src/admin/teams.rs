use laravel::container::Inject;
use panel::Team;
use spatie_permission::{Registrar, TeamRole};

use crate::models::{Company, User};
use crate::policies::SYSTEM_TEAM;

pub async fn teams(user: User) -> laravel::Result<Vec<Team>> {
    let registrar: Inject<Registrar<TeamRole>> = laravel::resolve().await?;
    let subject = registrar.for_model(&user)?;
    let in_system_team = subject.for_team(SYSTEM_TEAM)?;
    let super_admin = in_system_team.has_role("super-admin").await?;
    let holds_system_team = !in_system_team.roles().await?.is_empty();

    let mut teams = Vec::new();
    if super_admin || holds_system_team {
        teams.push(Team::new(SYSTEM_TEAM, "All companies"));
    }
    let companies = if super_admin {
        Company::query()
    } else {
        subject.teams(Company::query())?
    };
    for company in companies.order_by("name").get().await? {
        teams.push(Team::new(company.id.to_string(), company.name));
    }

    Ok(teams)
}
