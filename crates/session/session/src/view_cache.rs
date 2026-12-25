//! Projected views from earlier drawings. Projecting an assembly takes seconds, and most changes
//! to a drawing leave its views as they are.

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

use allsmith_kernel_proto::{KernelRequest, ProjectedView};

const MOST_VIEWS: usize = 64;
/// All views together. A point takes 16 bytes.
const MOST_POINTS: usize = 2_000_000;

struct Entry {
    /// Names the geometry by state ids, so its answer never changes.
    request: KernelRequest,
    view: ProjectedView,
    points: usize,
}

/// The view used last comes first.
#[derive(Default)]
pub(crate) struct ViewCache(Mutex<VecDeque<Entry>>);

impl ViewCache {
    pub fn get(&self, request: &KernelRequest) -> Option<ProjectedView> {
        let mut entries = self.entries();
        let place = entries.iter().position(|entry| entry.request == *request)?;
        let entry = entries.remove(place)?;
        let view = entry.view.clone();
        entries.push_front(entry);
        Some(view)
    }

    pub fn keep(&self, request: KernelRequest, view: ProjectedView) {
        let lines = view.visible.iter().chain(&view.hidden).chain(view.cut_faces.iter().flatten());
        let points = lines.map(Vec::len).sum();
        if points > MOST_POINTS {
            return;
        }
        let mut entries = self.entries();
        entries.push_front(Entry { request, view, points });
        let mut total = 0;
        let fits = |entry: &&Entry| {
            total += entry.points;
            total <= MOST_POINTS
        };
        let kept = entries.iter().take(MOST_VIEWS).take_while(fits).count();
        entries.truncate(kept);
    }

    fn entries(&self) -> MutexGuard<'_, VecDeque<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use allsmith_kernel_proto::ViewRequest;

    use super::*;

    fn request(number: usize) -> KernelRequest {
        let view = ViewRequest { toward_viewer: [number as f64, 0.0, 1.0], up: [0.0, 1.0, 0.0], section: None };
        KernelRequest::ProjectView { items: Vec::new(), view }
    }

    fn view(points: usize) -> ProjectedView {
        ProjectedView { hidden: vec![vec![[0.0, 0.0]; points]], ..ProjectedView::default() }
    }

    fn held(cache: &ViewCache, numbers: std::ops::Range<usize>) -> Vec<usize> {
        let held: Vec<_> = cache.entries().iter().map(|entry| entry.request.clone()).collect();
        numbers.filter(|number| held.contains(&request(*number))).collect()
    }

    #[test]
    fn the_views_used_last_are_kept() {
        let cache = ViewCache::default();
        for number in 0..MOST_VIEWS {
            cache.keep(request(number), view(number));
        }
        assert_eq!(cache.get(&request(0)), Some(view(0)));
        cache.keep(request(MOST_VIEWS), view(1));
        assert_eq!(cache.get(&request(1)), None, "it was not used for longest");
        assert_eq!(held(&cache, 0..MOST_VIEWS + 1).len(), MOST_VIEWS);
    }

    #[test]
    fn large_views_push_out_others_and_too_large_ones_are_not_kept() {
        let cache = ViewCache::default();
        for number in 0..5 {
            cache.keep(request(number), view(MOST_POINTS / 3));
        }
        assert_eq!(held(&cache, 0..5), [2, 3, 4]);
        cache.keep(request(5), view(MOST_POINTS + 1));
        assert_eq!(held(&cache, 0..6), [2, 3, 4]);
    }
}
