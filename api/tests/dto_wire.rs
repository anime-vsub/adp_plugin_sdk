//! Wire-format checks for the Komorei-compatible home components, listings,
//! filters and metadata category links.

use api::{
    layout, AnimeWithEpisode, CategoryLink, Episode, Filter, FilterItem, FilterKind, FilterValue,
    HomeLink, HomeSection, Listing, ListingKind, PagedRequest, SearchQuery, SortFilterDefault,
};
use serde_json::json;

fn card() -> api::MediaCard {
    api::MediaCard {
        id: "series-1".into(),
        url: "https://example.test/series-1".into(),
        title: "Rich Show".into(),
        titles: vec![api::LocalizedTitle {
            language: Some("ja".into()),
            title: "リッチショー".into(),
        }],
        badges: vec!["Vietsub".into()],
        ..Default::default()
    }
}

#[test]
fn filter_descriptor_round_trips_external_kind() {
    let filter = Filter {
        id: "genre".into(),
        title: Some("Thể loại".into()),
        hide_from_header: None,
        kind: FilterKind::MultiSelect {
            is_genre: true,
            can_exclude: false,
            uses_tag_style: true,
            options: vec!["Hành động".into(), "Phiêu lưu".into()],
            ids: None,
            default_included: None,
            default_excluded: None,
        },
    };
    let value = serde_json::to_value(&filter).unwrap();
    assert_eq!(value["id"], "genre");
    assert_eq!(value["kind"]["multi_select"]["is_genre"], true);
    assert_eq!(
        value["kind"]["multi_select"]["options"],
        json!(["Hành động", "Phiêu lưu"])
    );
    let parsed: Filter = serde_json::from_value(json!({
        "id": "sort",
        "title": "Sắp xếp",
        "kind": {
            "sort": {
                "options": ["Mới nhất", "Xem nhiều"],
                "default": {"index": 1, "ascending": false}
            }
        }
    }))
    .unwrap();
    assert_eq!(parsed.id, "sort");
    assert_eq!(
        parsed.kind,
        FilterKind::Sort {
            can_ascend: true,
            options: vec!["Mới nhất".into(), "Xem nhiều".into()],
            default: Some(SortFilterDefault {
                index: 1,
                ascending: false,
            }),
        }
    );
}

#[test]
fn filter_values_round_trip_and_apply_to_search_queries() {
    let values = vec![
        FilterValue::Text {
            id: "q".into(),
            value: "goblin".into(),
        },
        FilterValue::Sort {
            id: "sort".into(),
            index: 2,
            ascending: false,
        },
        FilterValue::Check {
            id: "completed".into(),
            value: 1,
        },
        FilterValue::Select {
            id: "year".into(),
            value: "2026".into(),
        },
        FilterValue::MultiSelect {
            id: "genre".into(),
            included: vec!["Hành động".into()],
            excluded: vec!["Kinh dị".into()],
        },
        FilterValue::Range {
            id: "score".into(),
            from: Some(7.0),
            to: Some(9.5),
        },
    ];
    let serialized = serde_json::to_value(&values).unwrap();
    assert_eq!(serialized[3]["select"]["id"], "year");
    assert_eq!(serialized[4]["multi_select"]["id"], "genre");
    assert_eq!(
        serialized[4]["multi_select"]["included"],
        json!(["Hành động"])
    );
    let parsed: Vec<FilterValue> = serde_json::from_value(serialized).unwrap();
    assert_eq!(parsed, values);

    let query = SearchQuery {
        text: String::new(),
        page: PagedRequest {
            page: 2,
            per_page: 24,
        },
        filters: values,
    };
    let round_trip: SearchQuery =
        serde_json::from_value(serde_json::to_value(&query).unwrap()).unwrap();
    assert_eq!(round_trip, query);
}

#[test]
fn home_sections_keep_component_payloads() {
    let listing = Listing {
        id: "latest".into(),
        name: "Mới nhất".into(),
        kind: ListingKind::Default,
    };
    let section = HomeSection::image_scroller(
        "banners",
        "Sự kiện",
        vec![HomeLink::url("Event", "https://example.test/event")],
    );
    assert_eq!(section.layout.as_deref(), Some(layout::IMAGE_SCROLLER));
    assert_eq!(section.links[0].kind.as_deref(), Some("url"));

    let links_section = HomeSection::links(
        "more",
        "Khám phá",
        vec![
            HomeLink::listing("Xem tất cả", listing.clone()),
            HomeLink::anime(card()),
        ],
    );
    let value = serde_json::to_value(&links_section).unwrap();
    let parsed: HomeSection = serde_json::from_value(value).unwrap();
    assert_eq!(parsed.links.len(), 2);
    assert_eq!(parsed.links[0].kind.as_deref(), Some("listing"));
    assert_eq!(
        parsed.links[0].listing.as_ref().unwrap().kind,
        ListingKind::Default
    );
    assert_eq!(parsed.links[1].anime.as_ref().unwrap().title, card().title);

    let updates = HomeSection::anime_episode_list(
        "updates",
        "Tập mới",
        vec![AnimeWithEpisode {
            anime: card(),
            episode: Episode {
                index: 1,
                label: "Tập 1".into(),
                episode_number: Some("1".into()),
                quality: Some("1080p".into()),
                date_uploaded_ms: Some(1_700_000_000_000),
                ..Default::default()
            },
        }],
        Some(6),
    );
    let parsed: HomeSection =
        serde_json::from_value(serde_json::to_value(&updates).unwrap()).unwrap();
    assert_eq!(parsed.episodes[0].episode.quality.as_deref(), Some("1080p"));
    assert_eq!(parsed.page_size, Some(6));

    let filters = HomeSection::filters(
        "chips",
        "Lọc nhanh",
        vec![FilterItem {
            title: "Hành động".into(),
            values: Some(vec![FilterValue::MultiSelect {
                id: "genre".into(),
                included: vec!["Hành động".into()],
                excluded: Vec::new(),
            }]),
        }],
    );
    let parsed: HomeSection =
        serde_json::from_value(serde_json::to_value(&filters).unwrap()).unwrap();
    assert_eq!(parsed.filters[0].title, "Hành động");
    assert_eq!(parsed.filters[0].values.as_ref().unwrap().len(), 1);

    let ranked = HomeSection::anime_list("rank", "Xếp hạng", vec![card()], true, None);
    assert!(ranked.ranking);
    assert_eq!(ranked.links.len(), 1);
    assert!(ranked.page_size.is_none());
    assert!(HomeSection::filters("empty", "Empty", vec![]).is_empty());
}

#[test]
fn metadata_category_links_carry_filter_values() {
    let link = CategoryLink {
        name: "2026".into(),
        filters: vec![FilterValue::Select {
            id: "year".into(),
            value: "2026".into(),
        }],
    };
    let mut rich = card();
    rich.source_id = Some("demo".into());
    rich.release_year = Some(link.clone());
    rich.genre_links = Some(vec![CategoryLink {
        name: "Fantasy".into(),
        filters: vec![FilterValue::MultiSelect {
            id: "genre".into(),
            included: vec!["Fantasy".into()],
            excluded: Vec::new(),
        }],
    }]);
    let round_trip: api::MediaCard =
        serde_json::from_value(serde_json::to_value(&rich).unwrap()).unwrap();
    assert_eq!(round_trip.source_id.as_deref(), Some("demo"));
    assert_eq!(round_trip.release_year, Some(link));
    assert_eq!(round_trip.genre_links.unwrap().len(), 1);
}

#[test]
fn media_card_uses_language_tagged_titles() {
    let value = serde_json::to_value(card()).unwrap();
    assert!(value.get("title_vn").is_none());
    assert!(value.get("title_en").is_none());
    assert_eq!(value["titles"][0]["language"], "ja");
    assert_eq!(value["titles"][0]["title"], "リッチショー");
    let round_trip: api::MediaCard = serde_json::from_value(value).unwrap();
    assert_eq!(round_trip, card());
}

#[test]
fn postcard_round_trips_filters_and_queries() {
    let filter = Filter {
        id: "genre".into(),
        title: Some("Thể loại".into()),
        hide_from_header: None,
        kind: FilterKind::MultiSelect {
            is_genre: true,
            can_exclude: false,
            uses_tag_style: true,
            options: vec!["Hành động".into(), "Phiêu lưu".into()],
            ids: None,
            default_included: None,
            default_excluded: None,
        },
    };
    let bytes = postcard::to_allocvec(&filter).unwrap();
    let decoded: Filter = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, filter);

    let query = SearchQuery {
        text: "demo".into(),
        page: PagedRequest {
            page: 1,
            per_page: 24,
        },
        filters: vec![FilterValue::MultiSelect {
            id: "genre".into(),
            included: vec!["Hành động".into()],
            excluded: Vec::new(),
        }],
    };
    let bytes = postcard::to_allocvec(&query).unwrap();
    let decoded: SearchQuery = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, query);
}
