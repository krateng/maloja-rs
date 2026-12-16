use crate::database::errors::MalojaError;
use crate::entity::{Album, Artist, EntityWithArtworkVariant, Track};
use crate::{AppState, images};
use log::{debug, warn};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
// were just storing the id here even tho we already resolved the handler
// this means in practice were getting it again and could theoretically fail to downcast it
// into the correct handler, but then we just silently fail
pub struct ImageFetchJob {
    pub source_id: u32,
    pub entity_kind: EntityWithArtworkVariant,
    pub entity_id: u32,
}

impl ImageFetchJob {
    async fn run(&self, state: &AppState) -> Result<(), MalojaError> {
        debug!(
            "Starting new fetch job for {} {} on {}",
            self.entity_kind, self.entity_id, self.source_id
        );
        // get handler, this also sets it up in the registry
        let Some(handler) = state
            .db
            .get_thirdparty_server(self.source_id, Some(state.client_registry.clone()))
            .await?
        else {
            warn!("ThirdParty {} was misconfigured!", self.source_id);
            return Ok(());
        };
        // get a client, setup a new gate if needed
        let client =
            state.client_registry.get(self.source_id).await.expect("Literally just set that up");
        // now we have the client that the consuming fetcher can freely use - we only enforce rate
        // limits on calls to the fetcher, the individual fetcher could theoretically make many
        // requests to the same API - this is up to the implementation
        match self.entity_kind {
            EntityWithArtworkVariant::Artist => {
                let handler = handler.as_artist_artwork_fetcher().expect("We queued a weird job");
                let artist = state.db.artist_info(self.entity_id).await?;
                let result = handler.fetch_artist_artwork(client, &artist.name).await?;
                images::set_remote_file::<Artist>(state, self.entity_id, result, self.source_id)
                    .await?;
            }
            EntityWithArtworkVariant::Album => {
                let handler = handler.as_album_artwork_fetcher().expect("We queued a weird job");
                let album = state.db.album_info(self.entity_id).await?;
                let result = handler
                    .fetch_album_artwork(
                        client,
                        &album.album_title,
                        &album.album_artists.into_iter().map(|a| a.name).collect(),
                    )
                    .await?;
                images::set_remote_file::<Album>(state, self.entity_id, result, self.source_id)
                    .await?;
            }
            EntityWithArtworkVariant::Track => {
                let handler = handler.as_track_artwork_fetcher().expect("We queued a weird job");
                let track = state.db.track_info(self.entity_id).await?;
                let result = handler
                    .fetch_track_artwork(
                        client,
                        &track.title,
                        &track.artists.into_iter().map(|a| a.name).collect(),
                    )
                    .await?;
                images::set_remote_file::<Track>(state, self.entity_id, result, self.source_id)
                    .await?;
            }
        };
        Ok(())
    }
}

#[derive(Clone)]
pub struct JobQueue {
    pending: Arc<Mutex<HashSet<ImageFetchJob>>>,
    tx: mpsc::Sender<ImageFetchJob>,
}
impl JobQueue {
    pub fn enqueue(&self, job: ImageFetchJob) -> bool {
        if !self.pending.lock().unwrap_or_else(PoisonError::into_inner).insert(job) {
            return false;
        }
        if self.tx.try_send(job).is_err() {
            // roll back so we can accept it later
            self.finish(job);
            return false;
        }
        true
    }

    fn finish(&self, job: ImageFetchJob) -> bool {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner).remove(&job)
    }
}

// releases job from pending on drop
struct FinishGuard {
    queue: JobQueue,
    job: ImageFetchJob,
}
impl Drop for FinishGuard {
    fn drop(&mut self) {
        self.queue.finish(self.job);
    }
}

const MAX_THREADS: usize = 8;
const QUEUE_SIZE: usize = 128;

pub fn setup(state: &AppState) -> (JoinHandle<()>, JobQueue, CancellationToken) {
    let (tx, rx) = mpsc::channel::<ImageFetchJob>(QUEUE_SIZE);
    let queue = JobQueue { pending: Arc::new(Mutex::new(HashSet::new())), tx };
    let shutdown = CancellationToken::new();

    let dispatcher =
        tokio::spawn(run_dispatcher(shutdown.clone(), rx, queue.clone(), state.clone()));

    (dispatcher, queue, shutdown)
}

async fn run_dispatcher(
    shutdown: CancellationToken,
    mut rx: mpsc::Receiver<ImageFetchJob>,
    queue: JobQueue,
    state: AppState,
) {
    let sem = Arc::new(Semaphore::new(MAX_THREADS));

    loop {
        // wait for cancel or next job
        let job = tokio::select! {
            _ = shutdown.cancelled() => break,
            job = rx.recv() => match job {
                Some(job) => job,
                None => break,
            },
        };

        // guard
        let guard = FinishGuard { queue: queue.clone(), job };

        // wait for cancel or free slot
        let permit = tokio::select! {
            _ = shutdown.cancelled() => break,
            p = sem.clone().acquire_owned() => p.expect("Someone closed my semaphore"),
        };

        // run job
        let state = state.clone();
        tokio::spawn(async move {
            match job.run(&state).await {
                Ok(_) => {
                    drop(guard);
                    drop(permit);
                }
                Err(MalojaError::ThirdPartyUpstreamError { message, url: _ }) => {
                    warn!(
                        "Image fetch job failed for {} ID {} from Source {}: {}",
                        job.entity_kind, job.entity_id, job.source_id, message
                    );
                }
                Err(e) => {
                    warn!(
                        "Image fetch job failed for {} ID {} from Source {}: {}",
                        job.entity_kind, job.entity_id, job.source_id, e
                    );
                }
            }
        });
    }
}
