# Tags

The `spatie-tags` feature connects the Tags field to [laravel-tags](https://crates.io/crates/spatie-laravel-tags). It's
optional: a panel without it works as before.

## Install

```toml
panel = { version = "...", features = ["spatie-tags"] }
spatie-laravel-tags = "0.1.2"
```

Register the provider, and add a migration that creates the tables:

```rust
providers.add(spatie_tags::service_provider());
```

```rust
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    spatie_tags::migrate(tx).await
}
```

Deleting a record leaves its tag assignments behind unless you listen for it. Register each tagged model in your
events:

```rust
.with_events(|events, _| {
    panel::tags::listen::<Car>(events);
})
```

## A Tags field

```rust
fn fields() -> Vec<Field<Car, User>> {
    vec![panel::tags::field::<CarsResource>("Features", "features", "features")]
}

fn filters() -> Vec<Filter<Car, User>> {
    vec![panel::tags::filter::<CarsResource>("feature", "Feature", "features")]
}
```

- The last argument is the tag type. Each field keeps its own vocabulary: features and languages never mix.
- The form suggests every tag of that type and accepts new ones. Saving replaces the record's tags of that type in the
  record's transaction, so a failed save changes nothing.
- The filter lists the type's tags and keeps the records that have the chosen one, inside the resource's `scope`. Its
  values are tag ids.
- Names are read and written in the `en` locale. Tags are stored under the model's morph name, such as `car`.

Tag types are a vocabulary shared by every team: an admin of one company sees tag names another company created as
suggestions. Don't put private words in tags.
