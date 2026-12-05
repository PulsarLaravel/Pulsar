use laravel::http::IntoResponse;
use laravel::model::Model;
use spatie_medialibrary::{Collection, Config, Conversion, Fit, Media, MediaLibrary, ModelRef};

use crate::Resource;
use crate::field::Field;

use super::{MediaHooks, MediaItem, MediaSlot, THUMB};

const THUMB_SIZE: u32 = 160;

pub fn image<M, U>(label: &'static str, name: &'static str) -> Field<M, U>
where
    M: Model + Clone + Send + Sync + 'static,
    U: Send + 'static,
{
    Field::image(label, name, hooks(name))
}

pub fn images<M, U>(label: &'static str, name: &'static str) -> Field<M, U>
where
    M: Model + Clone + Send + Sync + 'static,
    U: Send + 'static,
{
    Field::images(label, name, hooks(name))
}

pub fn file<M, U>(label: &'static str, name: &'static str) -> Field<M, U>
where
    M: Model + Clone + Send + Sync + 'static,
    U: Send + 'static,
{
    Field::file(label, name, hooks(name))
}

pub fn register<R: Resource>(library: &mut MediaLibrary) {
    for field in R::fields() {
        let thumbnailed = matches!(field.component(), "image" | "images");
        if field.media_parts().is_none() || !thumbnailed {
            continue;
        }
        library.register_collection(
            <R::Model as Model>::META.morph,
            Collection::new(field.attribute).conversion(
                Conversion::new(THUMB)
                    .fit(Fit::Crop, THUMB_SIZE, THUMB_SIZE)
                    .non_queued(),
            ),
        );
    }
}

pub fn private_disk(config: &mut laravel::config::Config) {
    let mut media = config.section::<Config>().clone();
    media.disk = "local".into();
    config.set(media);
}

pub fn listen<M>(events: &mut laravel::event::Dispatcher)
where
    M: Model + Clone + Send + Sync + 'static,
{
    events.listen(
        |event: laravel::event::Event<laravel::model::Deleted<M>>| async move {
            let owner = ModelRef::from_model(&event.model)?;
            library().await?.delete_owner(&owner, false).await?;

            Ok(())
        },
    );
}

async fn library() -> laravel::Result<MediaLibrary> {
    let library = laravel::resolve::<MediaLibrary>().await?;

    Ok((*library).clone())
}

fn item_of(media: Media) -> MediaItem {
    MediaItem {
        id: media.id,
        thumbnail: media.has_generated_conversion(THUMB),
        name: media.file_name,
        size: media.size,
        mime_type: media.mime_type,
    }
}

fn hooks<M, U>(collection: &'static str) -> MediaHooks<M, U>
where
    M: Model + Clone + Send + Sync + 'static,
    U: Send + 'static,
{
    MediaHooks::new(
        move |_user: U, record: M| async move {
            let owner = ModelRef::from_model(&record)?;
            let media = library().await?.get_media(&owner, collection).await?;

            Ok(media.into_iter().map(item_of).collect())
        },
        move |_user: U, record: M, slots: Vec<MediaSlot>| async move {
            sync(record, collection, slots).await
        },
        move |_user: U, _record: M, id: i64, conversion: String| async move {
            let library = library().await?;
            let media = library.find(id).await?;

            Ok(library.response(&media, &conversion, true)?.into_response())
        },
    )
}

async fn sync<M: Model>(record: M, collection: &str, slots: Vec<MediaSlot>) -> laravel::Result<()> {
    let library = library().await?;
    let owner = ModelRef::from_model(&record)?;
    let kept: Vec<i64> = slots
        .iter()
        .filter_map(|slot| match slot {
            MediaSlot::Kept(id) => Some(*id),
            MediaSlot::Added(_) => None,
        })
        .collect();
    for media in library.get_media(&owner, collection).await? {
        if !kept.contains(&media.id) {
            library.delete_media(media.id).await?;
        }
    }
    let mut order = Vec::with_capacity(slots.len());
    for slot in slots {
        let upload = match slot {
            MediaSlot::Kept(id) => {
                order.push(id);
                continue;
            }
            MediaSlot::Added(upload) => upload,
        };
        let media = library
            .add_media_from_disk(&owner, &upload.disk, &upload.key)
            .await?
            .using_file_name(upload.name)
            .preserving_original()
            .to_media_collection(collection, None)
            .await?;
        order.push(media.id);
    }
    if order.is_empty() {
        return Ok(());
    }

    Ok(library.set_new_order(&owner, &order, 1).await?)
}
