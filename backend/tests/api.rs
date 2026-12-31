mod common;

use axum::http::{Method, StatusCode, header};
use common::{TestApp, box_stl};
use serde_json::json;

#[tokio::test]
async fn creates_a_project_with_a_normalized_note() {
    let app = TestApp::new().await;
    let project = app
        .create_project(json!({
            "name": "Moteur V8 électrique",
            "description": "Scale model",
            "tags": ["Voiture", "Moteur", "voiture"],
            "source_url": "https://example.com/v8"
        }))
        .await;
    assert_eq!(project["slug"], "moteur-v8-electrique");
    assert_eq!(project["name"], "Moteur V8 électrique");
    assert_eq!(project["tags"], json!(["voiture", "moteur"]));
    assert_eq!(project["source_url"], "https://example.com/v8");
    assert!(project["notes"].as_str().unwrap().contains("## Print settings"));

    let note = std::fs::read_to_string(app.library_dir().join("moteur-v8-electrique/note.md")).unwrap();
    assert!(note.starts_with("---\nid: "));
    assert!(note.contains(&format!("id: {}", project["id"].as_str().unwrap())));
    assert!(note.contains("name: Moteur V8 électrique"));
    assert!(note.contains("- voiture\n- moteur"));
    assert!(note.contains("## Print settings"));

    // Same name: a numbered folder.
    let second = app
        .create_project(json!({ "name": "Moteur V8 électrique" }))
        .await;
    assert_eq!(second["slug"], "moteur-v8-electrique-2");

    let empty = app
        .request(Method::POST, "/api/projects", Some(json!({ "name": "  " })))
        .await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
    assert_eq!(empty.json()["error"]["code"], "bad_request");
}

#[tokio::test]
async fn uploads_files_into_kind_folders() {
    let app = TestApp::new().await;
    app.create_project(json!({ "name": "Gearbox" })).await;

    let response = app
        .upload(
            "gearbox",
            &[
                ("Engine Block.STL", &box_stl([20.0, 10.0, 5.0])),
                ("gearbox.scad", b"cube([10, 10, 10]);"),
                ("photo.png", &tiny_png()),
            ],
        )
        .await;
    assert_eq!(
        response.status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&response.bytes)
    );
    let files = response.json();
    assert_eq!(files[0]["path"], "models/engine-block.stl");
    assert_eq!(files[0]["kind"], "model");
    assert_eq!(files[0]["mesh"]["triangles"], 12);
    assert_eq!(files[0]["mesh"]["size_x"], 20.0);
    assert_eq!(files[0]["mesh"]["size_z"], 5.0);
    assert_eq!(files[1]["path"], "cad/gearbox.scad");
    assert_eq!(files[1]["kind"], "cad");
    assert_eq!(files[2]["path"], "images/photo.png");
    assert!(
        app.library_dir()
            .join("gearbox/models/engine-block.stl")
            .is_file()
    );

    // Same name again: numbered copy, or replacement with overwrite.
    let again = app
        .upload("gearbox", &[("engine block.stl", &box_stl([1.0, 1.0, 1.0]))])
        .await;
    assert_eq!(again.json()[0]["path"], "models/engine-block-2.stl");
    let replaced = app
        .upload_to(
            "/api/projects/gearbox/files?overwrite=true",
            &[("Engine Block 2.STL", &box_stl([2.0, 2.0, 2.0]))],
        )
        .await;
    assert_eq!(replaced.status, StatusCode::CREATED);
    assert_eq!(replaced.json()[0]["path"], "models/engine-block-2.stl");
    assert_eq!(replaced.json()[0]["mesh"]["size_x"], 2.0);
    let trashed: Vec<_> = std::fs::read_dir(app.library.config().trash_dir())
        .unwrap()
        .map(|e| e.unwrap().path().join("models/engine-block-2.stl"))
        .collect();
    assert_eq!(trashed.len(), 1);
    assert_eq!(
        std::fs::read(&trashed[0]).unwrap(),
        box_stl([1.0, 1.0, 1.0]),
        "the replaced file is kept in the trash"
    );

    let project = app.get_json("/api/projects/gearbox").await;
    assert_eq!(project["files"].as_array().unwrap().len(), 4);
    // A picture is preferred as cover.
    let photo_id = files[2]["id"].as_i64().unwrap();
    assert_eq!(project["cover_file_id"], photo_id);

    let stl_id = files[0]["id"].as_i64().unwrap();
    let content = app
        .get(&format!("/api/files/{stl_id}/content?download=true"))
        .await;
    assert_eq!(content.status, StatusCode::OK);
    assert_eq!(content.bytes, box_stl([20.0, 10.0, 5.0]));
    assert_eq!(content.header(header::CONTENT_TYPE), "model/stl");
    assert!(
        content
            .header(header::CONTENT_DISPOSITION)
            .starts_with("attachment; filename=\"engine-block.stl\"")
    );
    assert_eq!(content.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");
    assert!(
        content
            .header(header::CONTENT_SECURITY_POLICY)
            .contains("sandbox")
    );

    let thumbnail = app.get(&format!("/api/files/{stl_id}/thumbnail")).await;
    assert_eq!(thumbnail.status, StatusCode::OK);
    assert_eq!(thumbnail.header(header::CONTENT_TYPE), "image/png");
    assert!(thumbnail.bytes.starts_with(b"\x89PNG"));

    let cover = app.get("/api/projects/gearbox/cover").await;
    assert_eq!(cover.status, StatusCode::OK);
    assert_eq!(cover.header(header::CONTENT_TYPE), "image/jpeg");

    let scad_id = files[1]["id"].as_i64().unwrap();
    assert_eq!(
        app.get(&format!("/api/files/{scad_id}/thumbnail")).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn rejects_unsupported_files() {
    let app = TestApp::new().await;
    app.create_project(json!({ "name": "Bracket" })).await;
    let response = app.upload("bracket", &[("setup.exe", b"MZ")]).await;
    assert_eq!(response.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(response.json()["error"]["code"], "unsupported_file_type");
    let response = app.upload("bracket", &[("noextension", b"x")]).await;
    assert_eq!(response.status, StatusCode::BAD_REQUEST);
    let response = app.upload("missing", &[("a.stl", b"x")]).await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    // Nothing is left behind in the temporary folder.
    let tmp = std::fs::read_dir(app.library.config().tmp_dir()).unwrap().count();
    assert_eq!(tmp, 0);
}

async fn search_fixture() -> TestApp {
    let app = TestApp::new().await;
    for (name, tags, description) in [
        ("Moteur V8", vec!["voiture", "moteur"], "Bloc moteur imprimable"),
        (
            "Boîte de vitesses",
            vec!["voiture", "transmission"],
            "Engrenages hélicoïdaux",
        ),
        ("Phone stand", vec!["desk"], "Adjustable stand"),
        ("汽车发动机模型", vec!["voiture"], "发动机"),
        ("Cable clip", vec!["desk", "wip"], "Clip for cables"),
    ] {
        app.create_project(json!({ "name": name, "tags": tags, "description": description }))
            .await;
    }
    app.upload("cable-clip", &[("clip.stl", &box_stl([1.0, 1.0, 1.0]))])
        .await;
    app
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

#[tokio::test]
async fn fuzzy_text_search() {
    let app = search_fixture().await;
    assert_eq!(app.search_names("moteur").await[0], "Moteur V8");
    // Typos, missing accents and prefixes.
    assert_eq!(app.search_names("motuer").await[0], "Moteur V8");
    assert_eq!(app.search_names("boite vitesse").await, ["Boîte de vitesses"]);
    assert_eq!(app.search_names("helicoidaux").await, ["Boîte de vitesses"]);
    assert_eq!(app.search_names("phon").await, ["Phone stand"]);
    assert_eq!(app.search_names("adjustible").await, ["Phone stand"]);
    // Chinese substring.
    assert_eq!(app.search_names("发动机").await, ["汽车发动机模型"]);
    assert_eq!(app.search_names("汽车").await, ["汽车发动机模型"]);
    // File names are indexed.
    assert_eq!(app.search_names("clip.stl").await, ["Cable clip"]);
    // Every word must match.
    assert!(app.search_names("moteur stand").await.is_empty());
    assert!(app.search_names("zzzzzz").await.is_empty());
}

#[tokio::test]
async fn tag_and_format_filters() {
    let app = search_fixture().await;
    assert_eq!(app.search_names("tags:voiture,moteur").await, ["Moteur V8"]);
    assert_eq!(
        sorted(app.search_names("tags:moteur|desk").await),
        ["Cable clip", "Moteur V8", "Phone stand"]
    );
    assert_eq!(
        sorted(app.search_names("#voiture -tags:moteur").await),
        ["Boîte de vitesses", "汽车发动机模型"]
    );
    assert_eq!(app.search_names("tags:desk -tag:wip").await, ["Phone stand"]);
    assert_eq!(app.search_names("tags:Desk stand").await, ["Phone stand"]);
    assert_eq!(app.search_names("ext:stl").await, ["Cable clip"]);
    assert!(app.search_names("tags:unknown").await.is_empty());

    let tags = app.get_json("/api/tags").await;
    assert_eq!(tags[0], json!({ "name": "voiture", "count": 3 }));
    let tags = app.get_json("/api/tags?q=DE").await;
    assert_eq!(tags, json!([{ "name": "desk", "count": 2 }]));
}

#[tokio::test]
async fn paginates_with_cursors() {
    let app = search_fixture().await;
    let first = app.search("", "&limit=2&sort=name").await;
    assert_eq!(first["total"], 5);
    assert_eq!(first["items"].as_array().unwrap().len(), 2);
    let cursor = first["next_cursor"].as_str().unwrap().to_string();
    let second = app
        .search("", &format!("&limit=2&sort=name&cursor={cursor}"))
        .await;
    let third = app
        .search(
            "",
            &format!(
                "&limit=2&sort=name&cursor={}",
                second["next_cursor"].as_str().unwrap()
            ),
        )
        .await;
    assert_eq!(third["items"].as_array().unwrap().len(), 1);
    assert!(third["next_cursor"].is_null());

    let mut slugs: Vec<String> = [&first, &second, &third]
        .iter()
        .flat_map(|page| page["items"].as_array().unwrap().iter())
        .map(|p| p["slug"].as_str().unwrap().to_string())
        .collect();
    let in_order = slugs.clone();
    slugs.dedup();
    assert_eq!(slugs.len(), 5, "pages must not overlap");
    assert_eq!(in_order[0], "boite-de-vitesses");

    let bad = app.get("/api/projects?cursor=nope").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn scan_indexes_folders_added_by_hand() {
    let app = TestApp::new().await;
    let dir = app.library_dir().join("manual-bracket");
    std::fs::create_dir_all(dir.join("print")).unwrap();
    std::fs::write(dir.join("Bracket.STL"), box_stl([40.0, 20.0, 10.0])).unwrap();
    std::fs::write(dir.join("print/bracket.gcode"), "G28\nG1 X10\n").unwrap();
    std::fs::write(dir.join("readme.exe"), "ignored").unwrap();

    let report = app.request(Method::POST, "/api/library/scan", None).await.json();
    assert_eq!(report["projects_added"], 1);
    assert_eq!(report["notes_created"], 1);
    assert_eq!(report["files_indexed"], 2);

    let note = std::fs::read_to_string(dir.join("note.md")).unwrap();
    assert!(note.contains("name: Manual bracket"));
    assert!(note.contains("created: "));

    let project = app.get_json("/api/projects/manual-bracket").await;
    assert_eq!(project["name"], "Manual bracket");
    let paths: Vec<&str> = project["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["Bracket.STL", "print/bracket.gcode"]);
    assert_eq!(project["files"][0]["mesh"]["size_x"], 40.0);

    // A second scan has nothing to do.
    let report = app.request(Method::POST, "/api/library/scan", None).await.json();
    assert_eq!(report["projects_added"], 0);
    assert_eq!(report["projects_updated"], 0);

    // Edited by hand: new tags are picked up and unknown keys are kept.
    let note = note.replace(
        "name: Manual bracket",
        "name: Wall bracket\ntags: [shelf, wall]\nprinter: MK4",
    );
    std::fs::write(dir.join("note.md"), note).unwrap();
    let report = app.request(Method::POST, "/api/library/scan", None).await.json();
    assert_eq!(report["projects_updated"], 1);
    assert_eq!(app.search_names("tags:shelf").await, ["Wall bracket"]);

    let patched = app
        .request(
            Method::PATCH,
            "/api/projects/manual-bracket",
            Some(json!({ "description": "For shelves" })),
        )
        .await;
    assert_eq!(patched.status, StatusCode::OK);
    let note = std::fs::read_to_string(dir.join("note.md")).unwrap();
    assert!(note.contains("printer: MK4"));
    assert!(note.contains("description: For shelves"));

    // Folder removed by hand.
    std::fs::remove_dir_all(&dir).unwrap();
    let report = app.request(Method::POST, "/api/library/scan", None).await.json();
    assert_eq!(report["projects_removed"], 1);
    assert_eq!(
        app.get("/api/projects/manual-bracket").await.status,
        StatusCode::NOT_FOUND
    );
    assert!(app.get_json("/api/tags").await.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn scan_handles_copied_and_broken_notes() {
    let app = TestApp::new().await;
    let original = app.create_project(json!({ "name": "Original" })).await;
    let library = app.library_dir();
    std::fs::create_dir_all(library.join("original-copy")).unwrap();
    std::fs::copy(
        library.join("original/note.md"),
        library.join("original-copy/note.md"),
    )
    .unwrap();

    let broken = "---\nname: [unclosed\n---\nkeep me\n";
    std::fs::create_dir_all(library.join("broken")).unwrap();
    std::fs::write(library.join("broken/note.md"), broken).unwrap();

    let report = app.request(Method::POST, "/api/library/scan", None).await.json();
    assert_eq!(report["projects_added"], 2);
    assert_eq!(report["errors"].as_array().unwrap().len(), 1);

    let copy = app.get_json("/api/projects/original-copy").await;
    assert_ne!(copy["id"], original["id"], "a copied folder gets its own id");
    assert_eq!(
        app.get_json(&format!("/api/projects/{}", original["id"].as_str().unwrap()))
            .await["slug"],
        "original"
    );

    // The broken note is indexed but never rewritten.
    assert_eq!(
        std::fs::read_to_string(library.join("broken/note.md")).unwrap(),
        broken
    );
    assert_eq!(app.get_json("/api/projects/broken").await["name"], "Broken");
    let patch = app
        .request(
            Method::PATCH,
            "/api/projects/broken",
            Some(json!({ "name": "x" })),
        )
        .await;
    assert_eq!(patch.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn updates_and_deletes() {
    let app = TestApp::new().await;
    app.create_project(json!({ "name": "Planter", "tags": ["garden"] }))
        .await;
    let files = app
        .upload("planter", &[("pot.stl", &box_stl([5.0, 5.0, 5.0]))])
        .await
        .json();

    let updated = app
        .request(
            Method::PATCH,
            "/api/projects/planter",
            Some(json!({ "tags": ["Garden", "Pot"], "notes": "PETG, 3 walls", "license": "CC-BY-4.0", "cover_path": "models/pot.stl" })),
        )
        .await
        .json();
    assert_eq!(updated["tags"], json!(["garden", "pot"]));
    assert_eq!(updated["notes"], "PETG, 3 walls\n");
    assert_eq!(updated["license"], "CC-BY-4.0");
    assert_eq!(updated["cover_path"], "models/pot.stl");
    let note = std::fs::read_to_string(app.library_dir().join("planter/note.md")).unwrap();
    assert!(note.contains("cover: models/pot.stl"));
    assert!(note.ends_with("\nPETG, 3 walls\n"));

    let bad_cover = app
        .request(
            Method::PATCH,
            "/api/projects/planter",
            Some(json!({ "cover_path": "../../etc/passwd" })),
        )
        .await;
    assert_eq!(bad_cover.status, StatusCode::BAD_REQUEST);

    let file_id = files[0]["id"].as_i64().unwrap();
    assert_eq!(
        app.request(Method::DELETE, &format!("/api/files/{file_id}"), None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert!(
        app.get_json("/api/projects/planter").await["files"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        app.get(&format!("/api/files/{file_id}")).await.status,
        StatusCode::NOT_FOUND
    );

    assert_eq!(
        app.request(Method::DELETE, "/api/projects/planter", None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert!(!app.library_dir().join("planter").exists());
    let trash: Vec<_> = std::fs::read_dir(app.library.config().trash_dir())
        .unwrap()
        .collect();
    assert_eq!(trash.len(), 2, "deleted files and projects go to the trash");
    assert_eq!(
        app.get("/api/projects/planter").await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(app.search("", "").await["total"], 0);
}

#[tokio::test]
async fn misc_routes() {
    let app = TestApp::new().await;
    let health = app.get_json("/api/health").await;
    assert_eq!(health["status"], "ok");
    let info = app.get_json("/api/info").await;
    assert!(
        info["extensions"]["model"]
            .as_array()
            .unwrap()
            .contains(&json!("stl"))
    );
    assert!(
        info["extensions"]["cad"]
            .as_array()
            .unwrap()
            .contains(&json!("scad"))
    );

    let missing = app.get("/api/nope").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.json()["error"]["code"], "not_found");

    // Client side routes get the web interface.
    let page = app.get("/projects/anything").await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.header(header::CONTENT_TYPE).starts_with("text/html"));
    assert_eq!(app.get("/missing.js").await.status, StatusCode::NOT_FOUND);
}

fn tiny_png() -> Vec<u8> {
    let image = image::RgbImage::from_pixel(4, 4, image::Rgb([200, 100, 50]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}
