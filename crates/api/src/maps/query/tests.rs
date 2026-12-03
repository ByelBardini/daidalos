use super::*;

fn pairs(raw: &[(&str, &str)]) -> Vec<(String, String)> {
    raw.iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

fn parse(raw: &[(&str, &str)]) -> Result<MapListQuery, MapListQueryError> {
    MapListQuery::from_query_pairs(&pairs(raw))
}

fn search(text: &str, sort: MapSort) -> MapListQuery {
    let scope = MapScope::Search(SearchText::new(text).unwrap());
    MapListQuery { scope, sort }
}

#[test]
fn root_folder_goes_and_comes_back() {
    let query = MapListQuery {
        scope: MapScope::Folder(None),
        sort: MapSort::Edited,
    };
    assert_eq!(query.to_query_string(), "folder=root&sort=edited");
    assert_eq!(
        parse(&[("folder", "root"), ("sort", "edited")]).unwrap(),
        query
    );
}

#[test]
fn search_goes_and_comes_back() {
    let query = search("cripta", MapSort::Name);
    assert_eq!(query.to_query_string(), "q=cripta&sort=name");
    assert_eq!(parse(&[("q", "cripta"), ("sort", "name")]).unwrap(), query);
}

#[test]
fn accented_search_is_percent_encoded_and_reads_back_decoded() {
    let query = search("ruína & cripta", MapSort::Created);
    assert_eq!(
        query.to_query_string(),
        "q=ru%C3%ADna%20%26%20cripta&sort=created"
    );
    assert_eq!(
        parse(&[("q", "ruína & cripta"), ("sort", "created")]).unwrap(),
        query
    );
}

#[test]
fn folder_and_tag_ids_go_and_come_back() {
    for scope in [
        MapScope::Folder(Some(FolderId::new("f-1"))),
        MapScope::Tag(TagId::new("t-1")),
    ] {
        let query = MapListQuery {
            scope,
            sort: MapSort::Edited,
        };
        let (key, value) = query.scope.to_pair();
        assert_eq!(
            query.to_query_string(),
            format!("{key}={value}&sort=edited")
        );
        assert_eq!(parse(&[(key, value)]).unwrap(), query);
    }
}

#[test]
fn two_scopes_are_refused() {
    let refused = parse(&[("folder", "x"), ("tag", "y")]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "map list takes one of folder, tag or q, got folder and tag"
    );
    assert!(matches!(
        parse(&[("q", "a"), ("q", "b")]),
        Err(MapListQueryError::ManyScopes { .. })
    ));
}

#[test]
fn missing_scope_is_refused() {
    assert_eq!(
        parse(&[("sort", "name")]),
        Err(MapListQueryError::MissingScope)
    );
    assert_eq!(parse(&[]), Err(MapListQueryError::MissingScope));
}

#[test]
fn unknown_sort_is_refused_citing_the_value() {
    let refused = parse(&[("folder", "root"), ("sort", "size")]).unwrap_err();
    assert!(refused.to_string().contains("got size"), "{refused}");
}

#[test]
fn unknown_param_repeated_sort_and_empty_id_are_refused() {
    let unknown = parse(&[("folder", "root"), ("page", "2")]).unwrap_err();
    assert!(unknown.to_string().contains("got page"), "{unknown}");
    let twice = parse(&[("folder", "root"), ("sort", "name"), ("sort", "name")]);
    assert_eq!(twice, Err(MapListQueryError::RepeatedSort));
    let empty = parse(&[("tag", "")]);
    assert_eq!(
        empty,
        Err(MapListQueryError::EmptyId {
            param: "tag".into()
        })
    );
}

#[test]
fn blank_search_is_refused_by_the_search_rule() {
    let refused = parse(&[("q", "   ")]).unwrap_err();
    assert_eq!(
        refused,
        MapListQueryError::Search(SearchTextError::Length { length: 0 })
    );
}
