//! Makes a cage of controls symmetric: finds which controls belong together from the face layout and
//! moves them so that the cage is mirrored about a plane or repeats around an axis.
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};

use cad_geom::symmetry::{CircularAxis, MirrorPlane, SymmetryMap, MAX_SECTORS};
use cad_geom::vec_geom::Vec3Geom;
use cad_values::Vec3;
use pairing::{pair, Pairing, Unpaired, Work, ON_FIXED};
use settling::{folded, group, groups, settled};

mod pairing;
mod settling;

/// Controls and the faces they span. A face lists its corners in order; two faces that share an edge
/// run along it in opposite directions.
#[derive(Clone, Copy, Debug)]
pub struct Cage<'a> {
    /// The controls.
    pub points: &'a [Vec3],
    /// The corners of each face, as indices of `points`.
    pub faces: &'a [Vec<usize>],
}

/// Which half of a cage a mirror keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MirrorKeep {
    /// The side the plane's normal points to.
    Positive,
    /// The other side.
    Negative,
    /// Neither: both halves meet in the middle.
    Average,
}

/// Which sector of a cage a circular repeat keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CircularKeep {
    /// None: all sectors meet in the middle.
    Average,
    /// The one around this control.
    Sector(usize),
}

/// The controls of a cage made symmetric.
#[derive(Debug)]
pub struct Symmetric {
    /// Where the controls go.
    pub points: Vec<Vec3>,
    /// The control each control is carried onto; its own for one on the plane or axis.
    pub partners: Vec<usize>,
    /// The controls of the kept side or sector, with those on the plane or axis; all of them when
    /// the copies were averaged.
    pub kept: Vec<bool>,
    /// What was done.
    pub report: Report,
}

/// What was done to the controls. Lengths are in the unit of the controls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    /// Mirrored pairs, or groups of one control per sector.
    pub groups: usize,
    /// Controls that now lie on the plane or the axis.
    pub fixed: usize,
    /// Controls that moved by more than the tolerance.
    pub moved: usize,
    /// The largest move.
    pub largest_move: f64,
    /// Controls whose image missed their partner by more than the tolerance before.
    pub mismatched: usize,
    /// The largest miss.
    pub deviation: f64,
}

/// Why a cage was not made symmetric.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unsymmetric {
    /// No control lies on one side of the plane.
    PlaneMisses,
    /// The controls do not lie all around the axis.
    AxisMisses,
    /// The layout is not mirrored about the plane.
    NotMirrored,
    /// The plane does not lie between the two halves: this many kept controls lie on the other side.
    Across(usize),
    /// The layout does not repeat around the axis this many times.
    NotRepeated {
        /// The number of sectors asked for.
        sectors: usize,
        /// The numbers of sectors the layout does repeat, ascending. `None` when the work limit was
        /// reached before all were tried.
        fits: Option<Vec<usize>>,
    },
    /// Copies of the kept sector would overlap.
    Folded,
    /// The cage has no such control to name the kept sector.
    NoControl,
    /// The control that should name the kept sector lies on the axis or belongs there.
    NoSector,
    /// The search reached its work limit.
    TooMuchWork,
}

/// Mirrors a cage about `plane`. Partners come from the face layout, so the two sides may differ by
/// any distance; `tolerance` only says which differences the report counts.
pub fn mirrored(
    cage: Cage<'_>,
    plane: MirrorPlane,
    keep: MirrorKeep,
    tolerance: f64,
) -> Result<Symmetric, Unsymmetric> {
    let mut heights = cage.points.iter().map(|&p| plane.height(p));
    if heights.clone().all(|h| h > -ON_FIXED) || heights.all(|h| h < ON_FIXED) {
        return Err(Unsymmetric::PlaneMisses);
    }
    let map = SymmetryMap::Mirror(plane);
    let pairing = pair(cage, &map, &mut Work::new()).map_err(|why| match why {
        Unpaired::Layout => Unsymmetric::NotMirrored,
        Unpaired::Work => Unsymmetric::TooMuchWork,
    })?;
    let side = |above: bool| {
        let sides = pairing.upper.iter().zip(&pairing.partners).enumerate();
        sides
            .map(|(v, (&upper, &partner))| upper == above || partner == v)
            .collect()
    };
    let kept = match keep {
        MirrorKeep::Positive => side(true),
        MirrorKeep::Negative => side(false),
        MirrorKeep::Average => vec![true; cage.points.len()],
    };
    let points = settled(cage, &map, &pairing, &kept).map_err(Unsymmetric::Across)?;
    Ok(symmetric(
        cage,
        &map,
        points,
        pairing.partners,
        kept,
        tolerance,
    ))
}

/// Repeats a cage around `axis`. Partners come from the face layout, as for [`mirrored`].
pub fn repeated(
    cage: Cage<'_>,
    axis: CircularAxis,
    keep: CircularKeep,
    tolerance: f64,
) -> Result<Symmetric, Unsymmetric> {
    if !surrounded(cage, axis) {
        return Err(Unsymmetric::AxisMisses);
    }
    let map = SymmetryMap::Circular(axis);
    let pairing = pair(cage, &map, &mut Work::new()).map_err(|why| match why {
        Unpaired::Layout => Unsymmetric::NotRepeated {
            sectors: axis.sectors(),
            fits: fitting_sectors(cage, axis),
        },
        Unpaired::Work => Unsymmetric::TooMuchWork,
    })?;
    let kept = match keep {
        CircularKeep::Average => vec![true; cage.points.len()],
        CircularKeep::Sector(control) => {
            let p = *cage.points.get(control).ok_or(Unsymmetric::NoControl)?;
            if pairing.partners.get(control) == Some(&control) || map.distance(p) <= ON_FIXED {
                return Err(Unsymmetric::NoSector);
            }
            sector(cage, axis, &pairing, control, p)
        }
    };
    let points = settled(cage, &map, &pairing, &kept)
        .ok()
        .filter(|points| !folded(cage, &map, &pairing.partners, points))
        .ok_or(Unsymmetric::Folded)?;
    Ok(symmetric(
        cage,
        &map,
        points,
        pairing.partners,
        kept,
        tolerance,
    ))
}

/// The controls of the sector around `control`, at `p`, and those on the axis. The sector grows from
/// the control along the edges, always to the control nearest by angle, and takes one copy of each
/// group. So it stays one piece where the angles alone cannot tell the copies apart. Pieces it does
/// not reach add their nearest copies.
fn sector(
    cage: Cage<'_>,
    axis: CircularAxis,
    pairing: &Pairing,
    control: usize,
    p: Vec3,
) -> Vec<bool> {
    // Of two copies half a sector either way, the one farther on is nearer.
    let middle = axis.angle(p) + 1e-9;
    let away = |q: Vec3| ((axis.angle(q) - middle + PI).rem_euclid(TAU) - PI).abs();
    // The bits of numbers that are not negative sort like the numbers.
    let ranked = |v: usize| Some((away(*cage.points.get(v)?).to_bits(), v));
    let partners = pairing.partners.iter().enumerate();
    let mut kept: Vec<bool> = partners.map(|(v, &partner)| v == partner).collect();
    let mut taken = kept.clone();
    let mark = |flags: &mut Vec<bool>, v: usize| flags.get_mut(v).map(|flag| *flag = true);
    let mut open = BTreeSet::from([(0, control)]);
    let mut all: BTreeSet<_> = (0..kept.len()).filter_map(ranked).collect();
    while let Some((_, nearest)) = open.pop_first().or_else(|| all.pop_first()) {
        if taken.get(nearest) != Some(&false) {
            continue;
        }
        mark(&mut kept, nearest);
        for copy in group(&pairing.partners, nearest) {
            mark(&mut taken, copy);
        }
        let beside = pairing.neighbours.get(nearest).into_iter().flatten();
        open.extend(beside.filter_map(|&w| ranked(w)));
    }
    kept
}

/// Whether the controls off the axis lie all around it: no plane through the axis has them all on
/// one side.
fn surrounded(cage: Cage<'_>, axis: CircularAxis) -> bool {
    let map = SymmetryMap::Circular(axis);
    let mut angles: Vec<f64> = cage
        .points
        .iter()
        .filter(|&&p| map.distance(p) > ON_FIXED)
        .map(|&p| axis.angle(p))
        .collect();
    angles.sort_by(f64::total_cmp);
    let Some(&first) = angles.first() else {
        return false;
    };
    let next = angles
        .iter()
        .skip(1)
        .copied()
        .chain(std::iter::once(first + TAU));
    angles.iter().zip(next).all(|(a, b)| b - a < PI)
}

/// The other numbers of sectors the layout repeats, ascending. `None` when the work limit is reached.
fn fitting_sectors(cage: Cage<'_>, axis: CircularAxis) -> Option<Vec<usize>> {
    let mut work = Work::new();
    let mut fits = Vec::new();
    for n in (2..=MAX_SECTORS).filter(|&n| n != axis.sectors()) {
        let map =
            CircularAxis::new(axis.point(), axis.direction(), n).map(SymmetryMap::Circular)?;
        match pair(cage, &map, &mut work) {
            Ok(_) => fits.push(n),
            Err(Unpaired::Layout) => {}
            Err(Unpaired::Work) => return None,
        }
    }
    Some(fits)
}

/// The result with its report.
fn symmetric(
    cage: Cage<'_>,
    map: &SymmetryMap,
    points: Vec<Vec3>,
    partners: Vec<usize>,
    kept: Vec<bool>,
    tolerance: f64,
) -> Symmetric {
    let count = |distances: &[f64]| distances.iter().filter(|&&by| by > tolerance).count();
    let largest = |distances: &[f64]| distances.iter().copied().fold(0.0, f64::max);
    let before = cage.points;
    let moves: Vec<f64> = before
        .iter()
        .zip(&points)
        .map(|(p, q)| p.dist(*q))
        .collect();
    let misses: Vec<f64> = before
        .iter()
        .zip(&partners)
        .filter_map(|(&p, &partner)| Some(map.point(p, 1).dist(*before.get(partner)?)))
        .collect();
    let fixed = partners.iter().enumerate().filter(|&(v, &p)| v == p);
    let report = Report {
        groups: groups(&partners).filter(|group| group.len() > 1).count(),
        fixed: fixed.count(),
        moved: count(&moves),
        largest_move: largest(&moves),
        mismatched: count(&misses),
        deviation: largest(&misses),
    };
    Symmetric {
        points,
        partners,
        kept,
        report,
    }
}

#[cfg(test)]
mod tests;
