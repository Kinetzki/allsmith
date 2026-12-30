//! What the kernel has found out for earlier drawings. Projecting an assembly takes seconds, and most changes
//! to a drawing leave its views as they are.

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

use allsmith_kernel_proto::{KernelRequest, KernelResponse};

const MOST_ANSWERS: usize = 64;
/// All answers together. A point takes 16 bytes.
const MOST_POINTS: usize = 2_000_000;

struct Entry {
    /// Names the geometry by state ids, so its answer never changes.
    request: KernelRequest,
    answer: KernelResponse,
    points: usize,
}

/// The answer used last comes first.
#[derive(Default)]
pub(crate) struct ViewCache(Mutex<VecDeque<Entry>>);

impl ViewCache {
    pub fn get(&self, request: &KernelRequest) -> Option<KernelResponse> {
        let mut entries = self.entries();
        let place = entries.iter().position(|entry| entry.request == *request)?;
        let entry = entries.remove(place)?;
        let answer = entry.answer.clone();
        entries.push_front(entry);
        Some(answer)
    }

    /// Views, and where parts can be seen in them. Other answers are not kept.
    pub fn keep(&self, request: KernelRequest, answer: &KernelResponse) {
        let points = match answer {
            KernelResponse::View(view) => {
                let lines = view.visible.iter().chain(&view.hidden).chain(&view.smooth);
                lines.chain(view.cut_faces.iter().flatten()).map(Vec::len).sum()
            }
            KernelResponse::Sightings(found) => found.iter().map(Vec::len).sum(),
            _ => return,
        };
        if points > MOST_POINTS {
            return;
        }
        let mut entries = self.entries();
        entries.push_front(Entry { request, answer: answer.clone(), points });
        let mut total = 0;
        let fits = |entry: &&Entry| {
            total += entry.points;
            total <= MOST_POINTS
        };
        let kept = entries.iter().take(MOST_ANSWERS).take_while(fits).count();
        entries.truncate(kept);
    }

    fn entries(&self) -> MutexGuard<'_, VecDeque<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use allsmith_kernel_proto::{ProjectedView, ViewRequest};

    use super::*;

    fn request(number: usize) -> KernelRequest {
        let view = ViewRequest::new([number as f64, 0.0, 1.0], [0.0, 1.0, 0.0]);
        KernelRequest::ProjectView { items: Vec::new(), view }
    }

    fn view(points: usize) -> KernelResponse {
        let hidden = vec![vec![[0.0, 0.0]; points]];
        KernelResponse::View(ProjectedView { hidden, ..ProjectedView::default() })
    }

    fn held(cache: &ViewCache, numbers: std::ops::Range<usize>) -> Vec<usize> {
        let held: Vec<_> = cache.entries().iter().map(|entry| entry.request.clone()).collect();
        numbers.filter(|number| held.contains(&request(*number))).collect()
    }

    #[test]
    fn the_views_used_last_are_kept() {
        let cache = ViewCache::default();
        for number in 0..MOST_ANSWERS {
            cache.keep(request(number), &view(number));
        }
        assert_eq!(cache.get(&request(0)), Some(view(0)));
        cache.keep(request(MOST_ANSWERS), &view(1));
        assert_eq!(cache.get(&request(1)), None, "it was not used for longest");
        assert_eq!(held(&cache, 0..MOST_ANSWERS + 1).len(), MOST_ANSWERS);
    }

    #[test]
    fn large_views_push_out_others_and_too_large_ones_are_not_kept() {
        let cache = ViewCache::default();
        for number in 0..5 {
            cache.keep(request(number), &view(MOST_POINTS / 3));
        }
        assert_eq!(held(&cache, 0..5), [2, 3, 4]);
        cache.keep(request(5), &view(MOST_POINTS + 1));
        assert_eq!(held(&cache, 0..6), [2, 3, 4]);
    }

    #[test]
    fn only_views_and_what_is_seen_in_them_are_kept() {
        let cache = ViewCache::default();
        let seen = KernelResponse::Sightings(vec![vec![[1.0, 2.0]], vec![]]);
        cache.keep(request(0), &seen);
        cache.keep(request(1), &KernelResponse::Pong);
        assert_eq!((cache.get(&request(0)), cache.get(&request(1))), (Some(seen), None));
    }
}
