//! The format-neutral contents of a GPS file.
//!
//! Readers turn a file into a [`Document`], and writers turn one back into a
//! file. `docs/format-feature-matrix.md` lists what each format can express
//! and which parts of it the document models. Only part of that is here so
//! far: the types are `#[non_exhaustive]` so the rest can be added.

use crate::model::TracePoint;

/// Everything read from a GPS file: its waypoints, routes and tracks.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Document {
    /// Standalone points of interest.
    pub waypoints: Vec<TracePoint>,
    /// Planned paths, which apps may recalculate between their points.
    pub routes: Vec<Route>,
    /// Recorded paths, which apps draw exactly as given.
    pub tracks: Vec<Track>,
}

impl Document {
    /// All track points, across all tracks and segments, in order.
    pub fn track_points(&self) -> impl Iterator<Item = &TracePoint> {
        self.tracks
            .iter()
            .flat_map(|track| &track.segments)
            .flat_map(|segment| &segment.points)
    }
}

impl From<Track> for Document {
    fn from(track: Track) -> Self {
        Self {
            tracks: vec![track],
            ..Self::default()
        }
    }
}

impl From<Route> for Document {
    fn from(route: Route) -> Self {
        Self {
            routes: vec![route],
            ..Self::default()
        }
    }
}

/// A recorded path, made of segments with gaps between them.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Track {
    /// The track's name, if it has one.
    pub name: Option<String>,
    /// The parts of the track, each an unbroken run of points.
    pub segments: Vec<Segment>,
}

impl Track {
    /// Creates an unnamed track with one segment holding `points`.
    pub fn from_points(points: Vec<TracePoint>) -> Self {
        Self {
            name: None,
            segments: vec![Segment { points }],
        }
    }
}

/// An unbroken run of track points.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Segment {
    /// The points, in recorded order.
    pub points: Vec<TracePoint>,
}

/// A planned path through a series of points.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Route {
    /// The route's name, if it has one.
    pub name: Option<String>,
    /// The points the route passes through, in order.
    pub points: Vec<RoutePoint>,
}

impl Route {
    /// Creates an unnamed route through `points`, with no calculated geometry.
    pub fn from_points(points: Vec<TracePoint>) -> Self {
        Self {
            name: None,
            points: points.into_iter().map(RoutePoint::new).collect(),
        }
    }

    /// The path the route describes: each route point followed by the
    /// calculated geometry of its leg, with only coordinates set.
    ///
    /// Consecutive points at the same position are merged. Without calculated
    /// geometry, this is just the route points, joined by straight lines.
    pub fn path(&self) -> Vec<TracePoint> {
        let mut path: Vec<TracePoint> = Vec::new();
        let legs = self
            .points
            .iter()
            .flat_map(|p| std::iter::once(&p.point).chain(&p.leg_geometry));
        for point in legs {
            let repeated = path
                .last()
                .is_some_and(|last| last.lat == point.lat && last.lon == point.lon);
            if !repeated {
                path.push(TracePoint::new(point.lat, point.lon));
            }
        }
        path
    }
}

/// A point on a route, with the calculated path from it to the next one.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RoutePoint {
    /// The point itself.
    pub point: TracePoint,
    /// Calculated road geometry from this point to the next, such as Garmin
    /// `gpxx:rpt` shape points. Empty when the route was never calculated.
    pub leg_geometry: Vec<TracePoint>,
}

impl RoutePoint {
    /// Creates a route point with no calculated geometry.
    pub fn new(point: TracePoint) -> Self {
        Self {
            point,
            leg_geometry: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coordinates(points: &[TracePoint]) -> Vec<(f64, f64)> {
        points.iter().map(|p| (p.lat, p.lon)).collect()
    }

    #[test]
    fn track_points_cross_tracks_and_segments() {
        let mut first = Track::from_points(vec![TracePoint::new(1.0, 1.0)]);
        first.segments.push(Segment {
            points: vec![TracePoint::new(2.0, 2.0)],
        });
        let second = Track::from_points(vec![TracePoint::new(3.0, 3.0)]);
        let document = Document {
            tracks: vec![first, second],
            ..Document::default()
        };
        let points: Vec<_> = document.track_points().cloned().collect();
        assert_eq!(coordinates(&points), [(1.0, 1.0), (2.0, 2.0), (3.0, 3.0)]);
    }

    #[test]
    fn path_follows_legs_and_merges_repeats_in_a_row() {
        let mut start = TracePoint::new(10.0, 20.0);
        start.elevation = Some(100.0);
        let mut first = RoutePoint::new(start);
        first.leg_geometry = vec![
            TracePoint::new(10.0, 20.0),
            TracePoint::new(10.1, 20.1),
            TracePoint::new(11.0, 21.0),
        ];
        let route = Route {
            name: None,
            points: vec![
                first,
                RoutePoint::new(TracePoint::new(11.0, 21.0)),
                RoutePoint::new(TracePoint::new(10.0, 20.0)),
            ],
        };
        let path = route.path();
        // Only repeats in a row merge, so returning to the start is kept.
        assert_eq!(
            coordinates(&path),
            [(10.0, 20.0), (10.1, 20.1), (11.0, 21.0), (10.0, 20.0)]
        );
        assert_eq!(path[0], TracePoint::new(10.0, 20.0));
    }

    #[test]
    fn empty_route_has_empty_path() {
        assert!(Route::default().path().is_empty());
    }
}
