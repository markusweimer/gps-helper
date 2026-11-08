# Format feature matrix

This is the design input for gps-helper's format-neutral `Document` model. It
lists what GPX, KML and GeoJSON can express and decides, for each feature,
where it lives when a file is read:

- **core**: modeled in `Document`, so it converts between formats.
- **pass**: kept as raw data tagged with its source format, and written back
  only when the output is that same format.
- **drop**: not kept. Reading it adds an entry to the conversion's loss report.

The goal is not a superset of all three formats. It is to model what our
profiles need, to keep everything else intact on a same-format round trip, and
to never lose data without saying so.

The "today" column records what the current GPX reader does, so we can see
what the refactor changes. Rows marked *(verify)* come from memory of the spec
and still need checking against the source document.

## Sources

- GPX 1.1: <https://www.topografix.com/GPX/1/1/gpx.xsd>
- GPX 1.0: <https://www.topografix.com/GPX/1/0/gpx.xsd>
- Garmin GPX extensions: GpxExtensions v3, TrackPointExtension v1 and v2,
  TripExtensions v1, all under <https://www8.garmin.com/xmlschemas/>
- KML 2.2: OGC 07-147r2, plus Google's `gx:` extensions
  (<https://developers.google.com/kml/documentation/kmlreference>)
- GeoJSON: RFC 7946
- GeoJSON conventions for data the RFC lacks: togeojson
  (<https://github.com/placemark/togeojson>) and simplestyle-spec

## Document structure

| Feature | GPX | KML | GeoJSON | Decision | Today (GPX) |
|---|---|---|---|---|---|
| Document name, description | `metadata/name`, `desc` | `Document/name`, `description` | none (foreign member at best) | core | ignored |
| Author, copyright, links | `metadata/author`, `copyright`, `link` | `atom:author`, `atom:link` | none | core (author, links); pass (copyright) | ignored |
| Document time | `metadata/time` | none | none | core | ignored |
| Keywords | `metadata/keywords` | none | none | pass | ignored |
| Bounds | `metadata/bounds` | `Region/LatLonAltBox` | `bbox` | computed when writing, not stored | ignored |
| Creator application | `gpx@creator` | none | none | core (read only; we write our own) | ignored |
| Grouping | flat: all `wpt`, then `rte`, then `trk` | nested `Folder`s in any order | flat `FeatureCollection` | core: a tree of folders. Flattening it for GPX or GeoJSON is reported as a loss | n/a |
| Item order | fixed by type | free | free | core: keep source order; GPX writer regroups by type | n/a |
| Visibility / open state | none | `visibility`, `open` | none | pass | n/a |

## The three kinds of item

GPX has three item types. KML and GeoJSON only have geometries, so each reader
has to work out which kind a geometry is.

| Feature | GPX | KML | GeoJSON | Decision |
|---|---|---|---|---|
| Waypoint | `wpt` | `Placemark` with `Point` | `Feature` with `Point` | core |
| Track (recorded path) | `trk` with `trkseg`s | `Placemark` with `LineString`, `MultiGeometry` of `LineString`s, `gx:Track` or `gx:MultiTrack` | `Feature` with `LineString` or `MultiLineString` | core |
| Route (planned path) | `rte` with `rtept`s | no equivalent | no equivalent; togeojson writes `properties._gpxType: "rte"` *(verify)* | core. A route read from KML or GeoJSON can only come from a profile or a flag, never from the file |
| Track segments | `trkseg` | `MultiGeometry` children, `gx:MultiTrack` children | `MultiLineString` parts | core |
| Polygon / area | none | `Polygon`, `LinearRing` | `Polygon`, `MultiPolygon` | pass for now (deferred, see Decisions) |
| 3D model, overlays, network links, tours | none | `Model`, `GroundOverlay`, `ScreenOverlay`, `PhotoOverlay`, `NetworkLink`, `gx:Tour` | none | pass |
| Mixed geometries | none | `MultiGeometry` with mixed types | `GeometryCollection` | split into one item per type. Reported as a loss when written back to the same format |

## Attributes shared by all items

| Feature | GPX | KML | GeoJSON | Decision | Today (GPX) |
|---|---|---|---|---|---|
| Name | `name` | `name` | `properties.name` or `title` (simplestyle) | core | routes only; dropped on tracks |
| Description | `desc` (plain text) | `description` (may be HTML) | `properties.description` | core, with a flag for whether it is HTML | ignored |
| Comment | `cmt` | none | none | core | points only |
| Source | `src` | none | none | core | ignored |
| Links | `link` (href, text, type) | `atom:link`, or inside the description | none | core | ignored |
| Number | `number` (rte, trk) | none | none | pass | ignored |
| Type / category | `type` | none (folder or style is the usual stand-in) | `properties.type` by convention | core | points only |
| Time span | from first and last point | `TimeStamp`, `TimeSpan` | none | core | n/a |
| Arbitrary key-value data | `extensions` | `ExtendedData/Data`, `SchemaData` | `properties` | core: a string-keyed map of typed values. GPX extensions that don't fit stay pass | pass |
| Line color, width | Garmin `gpxx:DisplayColor` (16 named colors), OsmAnd `osmand:color`, `osmand:width` *(verify)* | `LineStyle/color` (`aabbggrr` hex!), `width` | simplestyle `stroke`, `stroke-width`, `stroke-opacity` | core: RGBA plus width in pixels. Garmin's named colors map to the nearest RGBA and back | pass |
| Icon / symbol | `sym` (free text; meaning depends on the app) | `IconStyle/Icon/href` | simplestyle `marker-symbol`, `marker-color` | core as text; mapping between symbol sets belongs to profiles | points only |
| Shared styles | none | `Style`, `StyleMap` (normal and highlight), `styleUrl` | none | resolve to each item's style when reading; KML writer can share styles again | n/a |

## Points

| Feature | GPX | KML | GeoJSON | Decision | Today (GPX) |
|---|---|---|---|---|---|
| Latitude, longitude | `lat`, `lon` attributes | `lon,lat` text | `[lon, lat]` | core, f64 | yes |
| Elevation | `ele`, meters, effectively above mean sea level | third coordinate; meaning set by `altitudeMode` | third coordinate, meters above the WGS 84 **ellipsoid** | core, with a datum tag (see below) | yes |
| Altitude mode | none | `clampToGround`, `relativeToGround`, `absolute`, `gx:clampToSeaFloor`, `gx:relativeToSeaFloor` | none | core (only `absolute` and clamped are useful for us) | n/a |
| Time per point | `time` (xsd:dateTime) | only in `gx:Track` (`when` list); else none | none; togeojson writes `coordTimes` or `coordinateProperties.times` *(verify)* | core | yes |
| Magnetic variation, geoid height | `magvar`, `geoidheight` | none | none | core | magvar only |
| GPS quality | `fix`, `sat`, `hdop`, `vdop`, `pdop`, `ageofdgpsdata`, `dgpsid` | none | none | core | hdop, vdop, pdop only |
| Per-point name, desc, cmt, sym, type, links | yes (`wpt` type is shared by all points) | none inside a line | none inside a line | core | name, cmt, sym, type |
| Speed, course | GPX 1.0 `speed`, `course`; Garmin TPX v2 `speed`, `course` *(verify `bearing`)* | `gx:angles` heading | none | core, one field each (see Decisions) | pass via extensions |
| Heart rate, cadence, temperature, depth | Garmin TPX `hr`, `cad`, `atemp`, `wtemp`, `depth`; gpxx `Temperature`, `Depth` | `gx:Track` `ExtendedData/SchemaData/gx:SimpleArrayData` | togeojson `coordinateProperties.heart` etc. *(verify)* | core for these named fields; other sensors stay pass | pass via extensions |
| Map-matched OSM way | our `gh:way_id` extension | none | none | core | yes |
| Road name from matching | none (not written) | none | none | core, in memory only | in memory |

## Routes

Routes are where the apps differ most, and where driving profiles need the
most care.

| Feature | GPX | Decision | Today (GPX) |
|---|---|---|---|
| Route points | `rtept` | core | yes |
| Via point or shaping point | Garmin `trp:ViaPoint` or `trp:ShapingPoint` on each `rtept` | core: every route point has a role (via, shaping, or unknown) | ignored |
| Stop duration, departure time | `trp:ViaPoint/trp:StopDuration`, `trp:DepartureTime` *(verify)* | core | ignored |
| Calculation and elevation mode | `trp:ViaPoint/trp:CalculationMode`, `trp:ElevationMode` *(verify)* | pass | ignored |
| Transportation mode | `trp:Trip/trp:TransportationMode` on `rte` *(verify)* | core | ignored |
| Calculated geometry between points | Garmin `gpxx:RoutePointExtension/gpxx:rpt` | core: a polyline attached to each leg | read and flattened into points |
| Point subclass | `gpxx:Subclass` | pass | ignored |
| Auto-named | `gpxx:RouteExtension/gpxx:IsAutoNamed` | pass | ignored |
| OsmAnd routing data | `osmand:route`, `osmand:types` in GPX made by OsmAnd's planner *(verify)* | core (OsmAnd is a primary target); exact fields come from OsmAnd's source | ignored |

## Waypoints

| Feature | GPX | KML | GeoJSON | Decision |
|---|---|---|---|---|
| Address, phone | `gpxx:WaypointExtension/gpxx:Address`, `gpxx:PhoneNumber` | `address`, `xal:AddressDetails`, `phoneNumber` | properties | core |
| Categories | `gpxx:Categories/gpxx:Category` | folder membership | properties | core (a list of strings) |
| Proximity alarm | `gpxx:Proximity` | none | none | core (useful for meeting points on club drives) |
| Display mode | `gpxx:DisplayMode` | `LabelStyle` | none | pass |
| Camera view | none | `LookAt`, `Camera` | none | pass |

## Mismatches the model has to handle

1. **Coordinate order.** GPX uses `lat`/`lon` attributes. KML and GeoJSON both
   use longitude first. Every reader test needs a point where swapping the two
   gives a different valid position.
2. **Elevation datum.** GPX `ele` and KML `absolute` altitudes are in practice
   above mean sea level. GeoJSON's are above the WGS 84 ellipsoid, which differs
   by up to about 100 m. Almost all software ignores this. We should tag each
   elevation with its datum, convert only when asked, and say in the loss
   report that we didn't convert.
3. **Time.** GPX times should be UTC but often have offsets or none. KML `when`
   also allows partial dates (a year, a year and month, a date). GeoJSON has no
   time, so writing times means picking a convention. We'll follow togeojson,
   since many tools already read that.
4. **Time on lines in KML.** Only `gx:Track` carries times per point. A
   `LineString` with a `TimeSpan` has times for the whole line only. The KML
   writer should use `gx:Track` whenever points have times.
5. **Folder trees.** KML nests folders; GPX and GeoJSON are flat. Writing a
   tree to a flat format could record the folder path in each item's `type` or
   properties, and reading that same file back could rebuild the tree.
6. **Colors.** KML writes `aabbggrr`, simplestyle and OsmAnd write `#rrggbb`
   (OsmAnd also `#aarrggbb` *(verify)*), and Garmin uses 16 names. The core
   stores RGBA; each writer converts.
7. **HTML descriptions.** KML descriptions are often HTML, including images.
   Writing them to GPX `desc` should convert to plain text unless a profile
   says the target app shows HTML.
8. **Antimeridian.** RFC 7946 says geometries crossing 180° should be split.
   GPX and KML don't. Readers must not "fix" a jump from 179.9° to −179.9°
   into a line around the globe, and the GeoJSON writer should split it.
9. **Precision.** GeoJSON and KML write numbers as text with any number of
   digits. Writers should round to a fixed precision (about 7 decimal places
   is 1 cm) so files stay small and round trips are stable.

## How we check this

- Each row above becomes at least one fixture in the test corpus, named by what
  it tests. A row isn't done until it has a fixture.
- Round trip in one format: reading and then writing gives a semantically equal
  document, compared on parsed values, not bytes.
- Across formats: the loss report lists exactly the features this table marks
  as drop or pass for the target format. Anything lost but not reported fails
  the test.
- `proptest` generates random documents to stress both kinds of round trip.

## Decisions

- **What goes in the core.** A feature is core if it exists in at least two
  formats or apps, if a filter needs it, or if a primary target app uses it.
  OsmAnd is a primary target. Everything else is pass.
- **Polygons are deferred.** They stay pass for now, so they survive KML to KML
  but not KML to GeoJSON. Adding them later only adds a new kind of item, so we
  will do it when a real file needs it.
- **Speed and course are one field each.** GPX 1.0 and Garmin TPX v2 values go
  into the same field. The GPX 1.0 writer uses the native elements; the GPX 1.1
  writer uses Garmin TPX v2. If a file has both and they disagree, the native
  value wins and the loss report notes the conflict. Speed calculated from
  times and positions is never stored; filters calculate it when needed.
- **OsmAnd data is core.** Its style fields map to the shared style, and its
  routing data (`osmand:route`, `osmand:types`) is modeled directly. Which
  fields exactly is decided by reading OsmAnd's GPX code, not from memory.
