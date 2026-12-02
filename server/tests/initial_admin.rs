//! A conta admin do `.env` contra o Postgres: o boot cria quando o nome não
//! existe e deixa a conta como está quando já existe.

use daidalos_api::auth::UserRole;
use daidalos_server::app::{AppPorts, seed_initial_admin};
use daidalos_server::config::{EnvSource, InitialAdmin};
use daidalos_server::modules::users::{InitialAdminOutcome, PgUserRepository, UserRepository};
use sqlx::PgPool;

struct AdminVars(&'static str, &'static str);

impl EnvSource for AdminVars {
    fn var(&self, name: &str) -> Option<String> {
        match name {
            "DAIDALOS_ADMIN_USERNAME" => Some(self.0.to_owned()),
            "DAIDALOS_ADMIN_PASSWORD" => Some(self.1.to_owned()),
            _ => None,
        }
    }
}

fn admin(username: &'static str, password: &'static str) -> InitialAdmin {
    let parsed = InitialAdmin::from_env(&AdminVars(username, password));
    assert!(matches!(parsed, Ok(Some(_))), "{parsed:?}");
    parsed.ok().flatten().unwrap_or_else(|| unreachable!())
}

#[sqlx::test(migrations = "./migrations")]
async fn first_boot_creates_the_admin_with_a_verifiable_password(pool: PgPool) {
    let ports = AppPorts::production();

    let outcome = seed_initial_admin(&pool, &ports, &admin("Mestre", "labirinto"))
        .await
        .unwrap();

    assert!(
        matches!(outcome, InitialAdminOutcome::Created(_)),
        "{outcome:?}"
    );
    let stored = PgUserRepository::new(pool)
        .find_by_username("mestre")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.role, UserRole::Admin);
    assert!(
        ports
            .hasher
            .verify("labirinto", &stored.password_hash)
            .unwrap()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn next_boot_with_another_password_leaves_the_account_untouched(pool: PgPool) {
    let ports = AppPorts::production();
    seed_initial_admin(&pool, &ports, &admin("mestre", "labirinto"))
        .await
        .unwrap();
    let users = PgUserRepository::new(pool.clone());
    let before = users.find_by_username("mestre").await.unwrap();

    let outcome = seed_initial_admin(&pool, &ports, &admin("MESTRE", "outra-senha"))
        .await
        .unwrap();

    assert!(
        matches!(outcome, InitialAdminOutcome::AlreadyExists(_)),
        "{outcome:?}"
    );
    assert_eq!(users.find_by_username("mestre").await.unwrap(), before);
}
