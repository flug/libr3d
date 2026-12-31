mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use base64::Engine as _;
use common::{TestApp, TestResponse, box_stl};
use libr3d::server::ServerOptions;
use serde_json::{Value, json};

const PROTOCOL: &str = "2025-06-18";

async fn rpc(app: &TestApp, method: &str, params: Value, auth: Option<&str>, host: &str) -> TestResponse {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("/mcp")
        .header(header::HOST, host)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream");
    if method != "initialize" {
        builder = builder.header("MCP-Protocol-Version", PROTOCOL);
    }
    if let Some(token) = auth {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    app.send(builder.body(Body::from(body.to_string())).unwrap())
        .await
}

/// Parses a JSON or SSE response body into the JSON-RPC message.
fn message(response: &TestResponse) -> Value {
    let text = String::from_utf8_lossy(&response.bytes);
    if let Ok(value) = serde_json::from_str::<Value>(&text) {
        return value;
    }
    let data = text
        .lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .map(str::trim)
        .find(|d| !d.is_empty())
        .unwrap_or_else(|| panic!("no JSON-RPC message in: {text}"));
    serde_json::from_str(data).unwrap()
}

async fn initialize(app: &TestApp) -> Value {
    let params = json!({
        "protocolVersion": PROTOCOL,
        "capabilities": {},
        "clientInfo": { "name": "libr3d-tests", "version": "1.0" }
    });
    let response = rpc(app, "initialize", params, None, "localhost").await;
    assert_eq!(
        response.status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&response.bytes)
    );
    message(&response)
}

/// Calls a tool and returns its result.
async fn call(app: &TestApp, name: &str, arguments: Value) -> Value {
    let response = rpc(
        app,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
        None,
        "localhost",
    )
    .await;
    assert_eq!(
        response.status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&response.bytes)
    );
    let message = message(&response);
    assert!(message.get("error").is_none(), "{name} failed: {message}");
    message["result"].clone()
}

#[tokio::test]
async fn lists_tools_with_annotations() {
    let app = TestApp::new().await;
    let init = initialize(&app).await;
    assert_eq!(init["result"]["serverInfo"]["name"], "libr3d");
    assert!(
        init["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("tags:car,engine")
    );

    let response = rpc(&app, "tools/list", json!({}), None, "localhost").await;
    let tools = message(&response)["result"]["tools"].as_array().unwrap().clone();
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "create_project",
            "get_file",
            "get_preview",
            "get_project",
            "list_tags",
            "rescan_library",
            "search_projects",
            "update_project",
            "upload_file"
        ]
    );
    let search = tools.iter().find(|t| t["name"] == "search_projects").unwrap();
    assert_eq!(search["annotations"]["readOnlyHint"], true);
    assert!(
        search["inputSchema"]["properties"]["query"]["description"]
            .as_str()
            .unwrap()
            .contains("tags:a,b")
    );
}

#[tokio::test]
async fn full_workflow() {
    let app = TestApp::new().await;
    initialize(&app).await;

    let created = call(
        &app,
        "create_project",
        json!({ "name": "Moteur V8", "tags": ["voiture", "moteur"], "description": "Scale engine" }),
    )
    .await;
    let project = &created["structuredContent"];
    assert_eq!(project["slug"], "moteur-v8");

    let stl = box_stl([30.0, 20.0, 10.0]);
    let uploaded = call(
        &app,
        "upload_file",
        json!({
            "project": "moteur-v8",
            "file_name": "Engine Block.stl",
            "content_base64": base64::engine::general_purpose::STANDARD.encode(&stl),
        }),
    )
    .await;
    assert_eq!(uploaded["structuredContent"]["path"], "models/engine-block.stl");
    assert_eq!(uploaded["structuredContent"]["mesh"]["size_x"], 30.0);

    call(
        &app,
        "upload_file",
        json!({
            "project": "moteur-v8",
            "file_name": "engine.scad",
            "content_base64": base64::engine::general_purpose::STANDARD.encode("cube(10);"),
        }),
    )
    .await;

    let found = call(&app, "search_projects", json!({ "query": "motuer tags:voiture" })).await;
    let items = found["structuredContent"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["slug"], "moteur-v8");
    assert_eq!(items[0]["formats"], json!(["scad", "stl"]));

    let detail = call(&app, "get_project", json!({ "project": project["id"] })).await;
    assert_eq!(detail["structuredContent"]["files"].as_array().unwrap().len(), 2);

    // Text files come back as text, binary files as base64 blobs.
    let scad = call(
        &app,
        "get_file",
        json!({ "project": "moteur-v8", "path": "cad/engine.scad" }),
    )
    .await;
    assert_eq!(scad["content"][1]["resource"]["text"], "cube(10);");
    assert_eq!(scad["content"][1]["resource"]["mimeType"], "text/x-openscad");
    let mesh = call(
        &app,
        "get_file",
        json!({ "project": "moteur-v8", "path": "models/engine-block.stl" }),
    )
    .await;
    let blob = mesh["content"][1]["resource"]["blob"].as_str().unwrap();
    assert_eq!(
        base64::engine::general_purpose::STANDARD.decode(blob).unwrap(),
        stl
    );

    let preview = call(&app, "get_preview", json!({ "project": "moteur-v8" })).await;
    assert_eq!(preview["content"][0]["type"], "image");
    assert_eq!(preview["content"][0]["mimeType"], "image/png");

    let updated = call(
        &app,
        "update_project",
        json!({ "project": "moteur-v8", "add_tags": ["V8"], "remove_tags": ["moteur"], "append_notes": "Printed in PETG." }),
    )
    .await;
    assert_eq!(updated["structuredContent"]["tags"], json!(["voiture", "v8"]));
    assert!(
        updated["structuredContent"]["notes"]
            .as_str()
            .unwrap()
            .ends_with("Printed in PETG.\n")
    );

    let tags = call(&app, "list_tags", json!({})).await;
    assert_eq!(tags["structuredContent"]["tags"].as_array().unwrap().len(), 2);

    let scan = call(&app, "rescan_library", json!({})).await;
    assert_eq!(scan["structuredContent"]["projects_total"], 1);
}

#[tokio::test]
async fn reports_tool_errors_to_the_model() {
    let app = TestApp::new().await;
    initialize(&app).await;
    let missing = call(&app, "get_project", json!({ "project": "nope" })).await;
    assert_eq!(missing["isError"], true);
    assert_eq!(missing["structuredContent"]["error"]["code"], "not_found");

    call(&app, "create_project", json!({ "name": "Clip" })).await;
    let bad = call(
        &app,
        "upload_file",
        json!({ "project": "clip", "file_name": "a.stl", "content_base64": "%%%" }),
    )
    .await;
    assert_eq!(bad["isError"], true);
    let unsupported = call(
        &app,
        "upload_file",
        json!({ "project": "clip", "file_name": "a.exe", "content_base64": "TVo=" }),
    )
    .await;
    assert_eq!(
        unsupported["structuredContent"]["error"]["code"],
        "unsupported_file_type"
    );
}

#[tokio::test]
async fn token_and_host_checks() {
    let app = TestApp::with_options(ServerOptions {
        mcp_token: Some("s3cret".into()),
        allowed_hosts: vec![],
    })
    .await;
    let params = json!({ "protocolVersion": PROTOCOL, "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } });
    let denied = rpc(&app, "initialize", params.clone(), None, "localhost").await;
    assert_eq!(denied.status, StatusCode::UNAUTHORIZED);
    let wrong = rpc(&app, "initialize", params.clone(), Some("nope"), "localhost").await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    let allowed = rpc(&app, "initialize", params.clone(), Some("s3cret"), "localhost").await;
    assert_eq!(allowed.status, StatusCode::OK);
    // DNS rebinding protection: unknown hosts are refused by default.
    let foreign = rpc(&app, "initialize", params.clone(), Some("s3cret"), "evil.example").await;
    assert!(foreign.status.is_client_error(), "got {}", foreign.status);

    let open = TestApp::with_options(ServerOptions {
        mcp_token: None,
        allowed_hosts: vec!["*".into()],
    })
    .await;
    let response = rpc(&open, "initialize", params, None, "libr3d.example.net:8080").await;
    assert_eq!(response.status, StatusCode::OK);
}
