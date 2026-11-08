//! Conversions between routes and tracks.

use crate::document::{Document, Route, Track};
use crate::model::TracePoint;

/// Builds a route with one route point per point, for route planners to fill
/// in road geometry between.
///
/// Route points keep only position and elevation. Each is named after its
/// road, or else its way ID, for readability in GPS apps.
pub fn route_from_points(points: &[TracePoint]) -> Route {
    let points = points
        .iter()
        .map(|point| {
            let mut route_point = TracePoint::new(point.lat, point.lon);
            route_point.elevation = point.elevation;
            route_point.extras.name = route_point_name(point);
            route_point
        })
        .collect();
    Route::from_points(points)
}

fn route_point_name(point: &TracePoint) -> Option<String> {
    match (point.road_name.as_deref(), point.way_id) {
        (Some(name), _) if !name.is_empty() => Some(name.to_owned()),
        (_, Some(way_id)) if way_id != 0 => Some(format!("way {way_id}")),
        _ => None,
    }
}

/// Turns each route into a track following its [`Route::path`], keeping the
/// waypoints. Tracks already in `document` are left out.
///
/// Apps draw a track exactly as given, where they may recalculate a route.
pub fn routes_to_tracks(document: &Document) -> Document {
    let tracks = document
        .routes
        .iter()
        .map(|route| {
            let mut track = Track::from_points(route.path());
            track.name = route.name.clone();
            track
        })
        .collect();
    Document {
        waypoints: document.waypoints.clone(),
        routes: Vec::new(),
        tracks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::RoutePoint;

    #[test]
    fn route_points_are_named_after_roads_or_ways() {
        let named = |lat, way, name: Option<&str>| {
            let mut point = TracePoint::new(lat, -105.0);
            point.way_id = way;
            point.road_name = name.map(str::to_owned);
            point
        };
        let route = route_from_points(&[
            named(40.0, Some(1), Some("Main & St")),
            named(40.01, Some(2), Some("")),
            named(40.02, Some(3), None),
            named(40.03, None, None),
            named(40.04, Some(0), None),
        ]);
        let names: Vec<_> = route
            .points
            .iter()
            .map(|p| p.point.extras.name.as_deref())
            .collect();
        assert_eq!(
            names,
            [Some("Main & St"), Some("way 2"), Some("way 3"), None, None]
        );
    }

    #[test]
    fn route_points_keep_only_position_elevation_and_name() {
        let mut point = TracePoint::new(1.0, 2.0);
        point.elevation = Some(3.0);
        point.way_id = Some(4);
        point.road_name = Some("Pass Road".to_owned());
        point.time = "2024-03-01T10:00:00Z".parse().ok();
        point.extras.comment = Some("busy".to_owned());

        let mut expected = TracePoint::new(1.0, 2.0);
        expected.elevation = Some(3.0);
        expected.extras.name = Some("Pass Road".to_owned());
        assert_eq!(route_from_points(&[point]).points[0].point, expected);
    }

    #[test]
    fn routes_become_tracks_after_the_waypoints() {
        let mut first = RoutePoint::new(TracePoint::new(1.0, 1.0));
        first.leg_geometry = vec![TracePoint::new(1.5, 1.5)];
        let mut named = Route {
            name: Some("Coast".to_owned()),
            points: vec![first, RoutePoint::new(TracePoint::new(2.0, 2.0))],
        };
        named.points[1].point.extras.name = Some("End".to_owned());
        let document = Document {
            waypoints: vec![TracePoint::new(5.0, 5.0)],
            routes: vec![named, Route::default()],
            tracks: vec![Track::from_points(vec![TracePoint::new(9.0, 9.0)])],
        };

        let converted = routes_to_tracks(&document);
        assert_eq!(converted.waypoints, document.waypoints);
        assert!(converted.routes.is_empty());
        assert_eq!(converted.tracks.len(), 2);
        assert_eq!(converted.tracks[0].name.as_deref(), Some("Coast"));
        assert_eq!(converted.tracks[0].segments[0].points.len(), 3);
        assert_eq!(converted.tracks[1].name, None);
        assert!(converted.tracks[1].segments[0].points.is_empty());
    }
}
