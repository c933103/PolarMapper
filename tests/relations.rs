// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use polar_mapper::{geometry::Pole, model::*, online, osm_io};
const P: Pole = Pole::South;

fn member(key: Key, role: &str) -> Member {
    Member {
        key,
        role: role.into(),
    }
}
fn tags(t: &str) -> Tags {
    Tags::from([("type".into(), t.into())])
}

fn fixture() -> (Graph, Graph) {
    let base=osm_io::read_osm(r#"<osm version="0.6">
      <node id="1" lat="-89.999" lon="0" version="2"/>
      <node id="2" lat="-89.999" lon="10" version="3"/>
      <node id="3" lat="-89.999" lon="20" version="4"/>
      <node id="4" lat="-89.999" lon="30" version="5"/>
      <way id="1" version="5"><nd ref="1"/><nd ref="2"/><tag k="highway" v="path"/></way>
      <way id="2" version="7"><nd ref="3"/><nd ref="4"/></way>
      <relation id="1" version="8"><member type="way" ref="1" role=""/><tag k="type" v="site"/></relation>
      <relation id="2" version="9"><member type="way" ref="2" role=""/><tag k="type" v="site"/></relation>
      </osm>"#).unwrap();
    let mut g = base.clone();
    for k in [Key::rel(2), Key::way(2), Key::node(4)] {
        g.delete(k).unwrap();
    }
    g.set_tags(
        Key::node(1),
        Tags::from([("name".into(), "one & two".into())]),
    )
    .unwrap();
    g.set_tags(
        Key::way(1),
        Tags::from([("highway".into(), "track".into())]),
    )
    .unwrap();
    let n = g.add_node([20., -50.], P, Tags::new()).unwrap();
    let w = g.alloc().unwrap();
    g.ways.insert(
        w,
        Way {
            refs: vec![3, n],
            version: None,
            tags: Tags::from([("highway".into(), "path".into())]),
        },
    );
    let child = g
        .set_relation(None, vec![member(Key::way(w), "")], tags("site"))
        .unwrap();
    let parent = g
        .set_relation(None, vec![member(child, "part")], tags("site"))
        .unwrap();
    g.set_relation(
        Some(1),
        vec![
            member(parent, "part"),
            member(Key::node(1), "label"),
            member(Key::way(1), ""),
            member(Key::node(1), "second & third"),
        ],
        tags("site"),
    )
    .unwrap();
    (base, g)
}
#[test]
fn paired_export_and_nested_create_order() {
    let (b, g) = fixture();
    let e = osm_io::export(&g, &b, P, "synthetic", "Offline test only").unwrap();
    let direct = online::upload_xml(&g, &b, P, 1234).unwrap();
    assert_eq!(e.counts, [4, 3, 3]);
    assert_eq!(osm_io::read_osm(&e.baseline).unwrap(), b);
    if let Some(dir) = std::env::var_os("POLAR_LEVEL0_FIXTURE") {
        for (name, s) in [
            ("baseline.osm", &e.baseline),
            ("edited.l0l", &e.level0),
            ("changes.osc", &e.osc),
            ("direct.osc", &direct),
        ] {
            std::fs::write(std::path::Path::new(&dir).join(name), s).unwrap();
        }
    }
    assert!(e.level0.contains("relation -4\n  type = site\n  wy -2\n"));
    assert!(e
        .level0
        .contains("relation -3\n  type = site\n  rel -4 part"));
    assert!(e
        .level0
        .contains("rel -3 part\n  nd 1 label\n  wy 1\n  nd 1 second & third"));
    assert_eq!(g.relations[&1].members[0].key, Key::rel(-4));
    for xml in [&direct, &e.osc] {
        assert!(
            xml.find("<relation id=\"-3\"").unwrap() < xml.find("<relation id=\"-4\"").unwrap(),
            "child must precede parent"
        );
    }
}
#[test]
fn nested_delete_order() {
    let (mut b, _) = fixture();
    b.relations
        .get_mut(&1)
        .unwrap()
        .members
        .push(member(Key::rel(2), "part"));
    let mut g = b.clone();
    g.delete(Key::rel(1)).unwrap();
    g.delete(Key::rel(2)).unwrap();
    for xml in [
        online::upload_xml(&g, &b, P, 1234).unwrap(),
        osm_io::export(&g, &b, P, "test", "Offline").unwrap().osc,
    ] {
        assert!(
            xml.find("<relation id=\"1\"").unwrap() < xml.find("<relation id=\"2\"").unwrap(),
            "parent must be removed first"
        );
    }
}

#[test]
fn via_node_via_chain_and_rejected_transaction() {
    let (mut b, _) = fixture();
    b.ways.insert(
        3,
        Way {
            version: Some(3),
            refs: vec![2, 3],
            tags: Tags::new(),
        },
    );
    let mut t = tags("restriction");
    t.insert("restriction".into(), "no_left_turn".into());
    let make = |via, to| {
        vec![
            member(Key::way(1), "from"),
            member(via, "via"),
            member(Key::way(to), "to"),
        ]
    };
    let mut h = History::new(b.clone(), b.clone());
    let k = h
        .transaction("turn", P, |g| {
            g.set_relation(None, make(Key::node(2), 3), t.clone())
        })
        .unwrap();
    let good = h.graph.clone();
    let err = h
        .transaction("gap", P, |g| {
            g.set_relation(Some(k.id), make(Key::node(4), 3), t.clone())
        })
        .unwrap_err();
    assert!(err.contains("Disconnected"));
    assert_eq!(good, h.graph);
    h.transaction("via way", P, |g| {
        g.set_relation(Some(k.id), make(Key::way(3), 2), t.clone())
    })
    .unwrap();
    h.undo();
    assert_eq!(good, h.graph);
    h.redo();
    assert_eq!(h.graph.relations[&k.id].members[1].key, Key::way(3));
    assert!(h.graph.clone().merge_nodes(2, 3).is_err());
    let mut broken = h.graph.clone();
    broken.relations.get_mut(&k.id).unwrap().members.remove(1);
    assert!(online::upload_xml(&broken, &b, P, 1)
        .unwrap_err()
        .contains("via"));
    assert!(osm_io::export(&broken, &b, P, "test", "check").is_err());
}

#[test]
fn route_gaps_and_directions_are_advisory_but_wrong_master_mode_is_blocked() {
    let (b, _) = fixture();
    let mut g = b.clone();
    let mut t = tags("route");
    t.insert("route".into(), "hiking".into());
    let r = g
        .set_relation(
            None,
            vec![member(Key::way(1), "forward"), member(Key::way(2), "")],
            t,
        )
        .unwrap();
    let review = polar_mapper::relation_checks::review;
    assert!(review(&g, &b).iter().any(|s| s.contains("gap")));
    g.ways.get_mut(&2).unwrap().refs = vec![3, 2];
    assert!(!review(&g, &b).iter().any(|s| s.contains("gap")));
    g.relations.get_mut(&r.id).unwrap().members[1].role = "forward".into();
    assert!(review(&g, &b).iter().any(|s| s.contains("gap")));
    let mut master = tags("route_master");
    master.insert("route_master".into(), "bus".into());
    g.set_relation(None, vec![member(r, "")], master).unwrap();
    assert!(validate_delta(&g, &b, P, true)
        .unwrap_err()
        .contains("same mode"));
    g.relations
        .get_mut(&r.id)
        .unwrap()
        .tags
        .insert("route".into(), "bus".into());
    validate_delta(&g, &b, P, true).unwrap();
}

#[test]
fn nested_cycle_missing_member_and_in_use_deletion_are_blocked() {
    let (b, mut g) = fixture();
    assert!(g.delete(Key::rel(-3)).is_err());
    g.relations
        .get_mut(&-3)
        .unwrap()
        .members
        .push(member(Key::rel(-4), ""));
    assert!(validate_delta(&g, &b, P, true)
        .unwrap_err()
        .contains("Cyclic"));
    g.relations.get_mut(&-3).unwrap().members = vec![member(Key::way(777), "")];
    assert!(validate_delta(&g, &b, P, true)
        .unwrap_err()
        .contains("Missing member"));
}

#[test]
fn multipolygon_stitches_reversed_ways_and_checks_holes() {
    let mut g = Graph::default();
    let mut n = vec![];
    for p in [
        [0., 0.],
        [40., 0.],
        [40., 40.],
        [0., 40.],
        [5., 5.],
        [10., 5.],
        [10., 10.],
        [5., 10.],
    ] {
        n.push(g.add_node(p, P, Tags::new()).unwrap());
    }
    let mut parts = vec![];
    for (refs, role) in [
        (vec![0, 1, 2], "outer"),
        (vec![0, 3, 2], "outer"),
        (vec![4, 5, 6, 7, 4], "inner"),
    ] {
        let w = g.alloc().unwrap();
        g.ways.insert(
            w,
            Way {
                version: None,
                refs: refs.into_iter().map(|i: usize| n[i]).collect(),
                tags: Tags::new(),
            },
        );
        parts.push(member(Key::way(w), role));
    }
    g.set_relation(None, parts, tags("multipolygon")).unwrap();
    validate_delta(&g, &Graph::default(), P, true).unwrap();
    g.move_nodes(&n[4..].iter().copied().collect(), P, |p| {
        [p[0] + 100., p[1]]
    })
    .unwrap();
    assert!(validate_delta(&g, &Graph::default(), P, true)
        .unwrap_err()
        .contains("inside"));
}

fn junction() -> Graph {
    let (mut g, _) = fixture();
    g.relations.clear();
    g.ways.get_mut(&1).unwrap().refs = vec![1, 2, 3];
    g
}

#[test]
fn split_join_reverse_all_route_occurrences() {
    let mut g = junction();
    let k = Key::way(1);
    let mut t = tags("route");
    t.insert("route".into(), "hiking".into());
    let r = g
        .set_relation(None, vec![member(k, "forward"), member(k, "backward")], t)
        .unwrap();
    let new = g.split(1, 2).unwrap();
    assert_eq!(
        g.relations[&r.id].members,
        vec![
            member(k, "forward"),
            member(new, "forward"),
            member(new, "backward"),
            member(k, "backward")
        ]
    );
    assert_eq!(g.join(1, new.id).unwrap(), k);
    assert_eq!(
        g.relations[&r.id].members,
        vec![member(k, "forward"), member(k, "backward")]
    );
    g.reverse(1).unwrap();
    assert_eq!(
        g.relations[&r.id].members,
        vec![member(k, "backward"), member(k, "forward")]
    );
}

#[test]
fn split_at_turn_retains_only_way_at_junction_and_blocks_ambiguous_join() {
    let mut g = junction();
    let mut t = tags("restriction");
    t.insert("restriction".into(), "no_left_turn".into());
    let r = g
        .set_relation(
            None,
            vec![
                member(Key::way(1), "from"),
                member(Key::node(3), "via"),
                member(Key::way(2), "to"),
            ],
            t,
        )
        .unwrap();
    let new = g.split(1, 2).unwrap();
    assert_eq!(g.relations[&r.id].members[0].key, new);
    let original = g.clone();
    assert!(g.join(1, new.id).is_err());
    assert_eq!(g, original);
}
#[test]
fn unroled_route_follows_previous_way_and_unsupported_split_is_atomic() {
    let mut g = junction();
    let k = Key::way(1);
    let mut t = tags("route");
    t.insert("route".into(), "hiking".into());
    let r = g
        .set_relation(None, vec![member(Key::way(2), ""), member(k, "")], t)
        .unwrap();
    let mut blocked = g.clone();
    blocked
        .set_relation(None, vec![member(k, "custom")], tags("custom"))
        .unwrap();
    let original = blocked.clone();
    assert!(blocked.split(1, 2).is_err());
    assert_eq!(original, blocked);
    let new = g.split(1, 2).unwrap();
    assert_eq!(
        g.relations[&r.id].members,
        vec![member(Key::way(2), ""), member(new, ""), member(k, "")]
    );
}

#[test]
fn polygon_picking_and_mesh_respect_holes_and_islands() {
    use polar_mapper::surfaces::surfaces;
    let mut g = Graph::default();
    let mut parts = vec![];
    for (lo, hi, role) in [
        (0., 50., "outer"),
        (5., 45., ""),
        (10., 40., "outer"),
        (15., 35., "inner"),
    ] {
        let mut refs = vec![];
        for p in [[lo, lo], [lo, hi], [hi, hi], [hi, lo]] {
            refs.push(g.add_node(p, P, Tags::new()).unwrap());
        }
        refs.push(refs[0]);
        let w = g.alloc().unwrap();
        g.ways.insert(
            w,
            Way {
                refs,
                tags: Tags::new(),
                version: None,
            },
        );
        parts.push(member(Key::way(w), role));
    }
    let k = g.set_relation(None, parts, tags("multipolygon")).unwrap();
    validate_delta(&g, &Graph::default(), P, true).unwrap();
    let areas = surfaces(&g, &g.relations[&k.id], P).unwrap();
    assert_eq!(areas.len(), 2);
    for (x, expected) in [
        (2., true),
        (7., false),
        (12., true),
        (17., false),
        (52., false),
    ] {
        assert_eq!(areas.iter().any(|s| s.contains([x, x])), expected);
    }
    let mut sum = 0.;
    for s in areas {
        assert_eq!(s.holes.len(), 1);
        let (pts, idx) = s.triangles().unwrap();
        for f in idx.chunks_exact(3) {
            let (a, b, c) = (pts[f[0] as usize], pts[f[1] as usize], pts[f[2] as usize]);
            sum += polar_mapper::geometry::signed_area(&[a, b, c, a]).abs();
        }
    }
    assert!((sum - 1400.).abs() < 0.1, "{sum}");
    g.relations.get_mut(&k.id).unwrap().members[1].role = "outer".into();
    assert!(validate_delta(&g, &Graph::default(), P, true).is_err());
}

#[test]
fn conditional_turn_rules_keep_internal_semicolons_and_check_every_clause() {
    let (mut b, _) = fixture();
    b.ways.insert(
        3,
        Way {
            version: Some(2),
            refs: vec![3, 2],
            tags: Tags::new(),
        },
    );
    b.ways.insert(
        4,
        Way {
            version: Some(2),
            refs: vec![2, 4],
            tags: Tags::new(),
        },
    );
    let mut g = b.clone();
    let mut t = tags("restriction");
    let key = "restriction:bus:conditional";
    t.insert(
        key.into(),
        "no_entry @ (Mo-Fr 08:00-10:00; Sa 10:00-11:00); no_entry @ wet".into(),
    );
    let id = g
        .set_relation(
            None,
            vec![
                member(Key::way(1), "from"),
                member(Key::way(3), "from"),
                member(Key::node(2), "via"),
                member(Key::way(4), "to"),
            ],
            t,
        )
        .unwrap()
        .id;
    validate_delta(&g, &b, P, true).unwrap();
    for bad in [
        "no_entry @ (wet",
        "no_entry @ ()",
        "no_entry @ (Mo-Fr 10:70-12:02)",
        "no_entry @ (weight > )",
        "no_entry @ (wet AND )",
        "no_entry @ (weight > -1)",
        "no_entry @ wet; no_left_turn @ snow",
        "no_entry @ wet; no_entry",
    ] {
        g.relations
            .get_mut(&id)
            .unwrap()
            .tags
            .insert(key.into(), bad.into());
        assert!(validate_delta(&g, &b, P, true).is_err(), "{bad}");
    }
}

#[test]
fn nested_bus_route_checks_stop_order_role_reversal_and_oneway_exceptions() {
    use polar_mapper::relation_checks::review;
    let (b, _) = fixture();
    let mut g = b.clone();
    let w = g.ways.get_mut(&2).unwrap();
    w.refs = vec![3, 2];
    w.tags.insert("oneway".into(), "yes".into());
    let mut t = tags("route");
    t.insert("route".into(), "bus".into());
    let child = g
        .set_relation(None, vec![member(Key::way(2), "forward")], t.clone())
        .unwrap();
    t.insert("type".into(), "superroute".into());
    t.insert("public_transport:version".into(), "2".into());
    let parent = g
        .set_relation(
            None,
            vec![
                member(Key::node(1), "stop"),
                member(Key::node(3), "stop_exit_only"),
                member(Key::way(1), "forward"),
                member(child, "backward"),
            ],
            t,
        )
        .unwrap();
    let note = |g: &Graph| {
        review(g, &b)
            .into_iter()
            .find(|v| v.starts_with(&format!("Relation {} •", parent.id)))
            .unwrap()
    };
    assert!(note(&g).contains("direction conflict"));
    g.ways
        .get_mut(&2)
        .unwrap()
        .tags
        .insert("oneway:bus".into(), "no".into());
    assert!(note(&g).contains("endpoints connect"));
    g.relations.get_mut(&parent.id).unwrap().members.swap(0, 1);
    assert!(note(&g).contains("stop order"));
    g.relations.get_mut(&parent.id).unwrap().members.swap(0, 2);
    assert!(note(&g).contains("after the way path"));
}

#[test]
fn split_out_and_back_follows_both_traversals_in_either_way_direction() {
    for flip in [false, true] {
        for target in [1, 2] {
            let mut g = junction();
            let mut t = tags("route");
            t.insert("route".into(), "hiking".into());
            let n = g.add_node([82., -40.], P, Tags::new()).unwrap();
            g.ways.get_mut(&2).unwrap().refs = vec![3, n, 4];
            if flip {
                g.ways.get_mut(&target).unwrap().refs.reverse()
            }
            let rel = g
                .set_relation(
                    None,
                    [1, 2, 2, 1]
                        .into_iter()
                        .map(|id| member(Key::way(id), ""))
                        .collect(),
                    t,
                )
                .unwrap();
            let other = g.split(target, if target == 1 { 2 } else { n }).unwrap().id;
            let (a, b) = if flip {
                (other, target)
            } else {
                (target, other)
            };
            let expected = if target == 1 {
                vec![a, b, 2, 2, b, a]
            } else {
                vec![1, a, b, b, a, 1]
            };
            assert_eq!(
                g.relations[&rel.id]
                    .members
                    .iter()
                    .map(|m| m.key.id)
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }
}

#[test]
fn roundabout_keeps_stop_progress_and_direction() {
    let (mut g, _) = fixture();
    g.ways.insert(
        8,
        Way {
            version: Some(1),
            refs: vec![2, 5, 3, 2],
            tags: Tags::from([("junction".into(), "roundabout".into())]),
        },
    );
    let mut r = Relation {
        version: None,
        tags: Tags::from([
            ("type".into(), "route".into()),
            ("route".into(), "bus".into()),
            ("public_transport:version".into(), "2".into()),
        ]),
        members: vec![
            member(Key::node(1), "stop"),
            member(Key::node(5), "stop"),
            member(Key::node(4), "stop"),
            member(Key::way(1), "forward"),
            member(Key::way(8), ""),
            member(Key::way(2), "forward"),
        ],
    };
    let check = polar_mapper::relation_checks::route_advice;
    assert!(check(&g, &r).starts_with("Path endpoints"));
    r.members[4].role = "backward".into();
    assert!(check(&g, &r).contains("direction conflict"));
    r.members[4].role = "forward".into();
    r.members.swap(0, 1);
    assert!(check(&g, &r).contains("stop order"));
}

#[test]
fn airport_perimeters_may_share_one_node_but_no_edges_or_overlap() {
    use polar_mapper::surfaces::surfaces;
    let mut g = Graph::default();
    let q = g.add_node([0., 0.], P, Tags::new()).unwrap();
    let mut ring = |x: f64, y: f64| {
        let mut refs = vec![q];
        for p in [[x, 0.], [x, y], [0., y]] {
            refs.push(g.add_node(p, P, Tags::new()).unwrap());
        }
        refs.push(q);
        let id = g.alloc().unwrap();
        g.ways.insert(
            id,
            Way {
                refs,
                tags: Tags::new(),
                version: None,
            },
        );
        member(Key::way(id), "outer")
    };
    let a = ring(10., 10.);
    let b = ring(-10., -10.);
    let c = ring(-10., 5.);
    let d = ring(3., 3.);
    let mut t = tags("multipolygon");
    t.insert("aeroway".into(), "aerodrome".into());
    let mut r = Relation {
        version: None,
        tags: t,
        members: vec![a, b],
    };
    assert_eq!(surfaces(&g, &r, P).unwrap().len(), 2);
    for invalid in [c, d] {
        r.members[1] = invalid;
        assert!(surfaces(&g, &r, P).is_err());
    }
}

#[test]
fn disconnect_incidental_crossing_but_keep_relation_connections() {
    let mut g = junction();
    g.ways.get_mut(&2).unwrap().refs = vec![2, 4];
    let mut t = tags("route");
    t.insert("route".into(), "hiking".into());
    let r = g
        .set_relation(
            None,
            vec![member(Key::way(1), ""), member(Key::way(2), "")],
            t,
        )
        .unwrap();
    let before = g.clone();
    assert!(g.disconnect(1, 2).is_err());
    assert_eq!(g, before);
    g.relations.get_mut(&r.id).unwrap().members.pop();
    let new = g.disconnect(1, 2).unwrap();
    assert_eq!(g.ways[&1].refs, vec![1, new.id, 3]);
    assert_eq!(g.ways[&2].refs, vec![2, 4]);
}
