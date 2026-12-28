use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    routing::RouterIntoService,
};
use sqlx::{AssertSqlSafe, PgPool};
use tower::{Service, ServiceExt};

use crate::{
    create_nbsp_router,
    database::{Invite, NbspConfig, UserInviteSettings},
};

async fn setup_test_fixture() -> (Router, PgPool) {
    let db_name_override = std::thread::current()
        .name()
        .unwrap()
        .replace("tests::", "");
    let pool = crate::database::initialize(None).await.unwrap();

    let query = AssertSqlSafe(format!("DROP DATABASE IF EXISTS {db_name_override};"));
    sqlx::query(query).execute(&pool).await.unwrap();

    let query = AssertSqlSafe(format!("CREATE DATABASE {db_name_override};"));
    sqlx::query(query).execute(&pool).await.unwrap();

    let pool = crate::database::initialize(Some(db_name_override))
        .await
        .unwrap();

    let config = NbspConfig::load(&pool).await.unwrap();
    (create_nbsp_router(&pool, &config).await, pool.clone())
}

struct TestFixture {
    router: RouterIntoService<Body>,
    pool: PgPool,
}

impl TestFixture {
    async fn new() -> Self {
        let (router, pool) = setup_test_fixture().await;
        Self {
            pool,
            router: router.into_service(),
        }
    }

    async fn call_get(
        &mut self,
        user: Option<&TestUser>,
        route: &str,
    ) -> axum::response::Response<Body> {
        let mut request = Request::get(route);
        if let Some(user) = user {
            for cookie in &user.cookies {
                request = request.header("Cookie", cookie);
            }
        }

        let request = request.body(Body::empty()).unwrap();
        self.router
            .ready()
            .await
            .unwrap()
            .call(request)
            .await
            .unwrap()
    }

    async fn call_post_form(
        &mut self,
        user: Option<&TestUser>,
        route: &str,
        body: String,
    ) -> axum::response::Response<Body> {
        let mut request =
            Request::post(route).header("Content-Type", "application/x-www-form-urlencoded");
        if let Some(user) = user {
            for cookie in &user.cookies {
                request = request.header("Cookie", cookie);
            }
        }

        let request = request.body(Body::from(body)).unwrap();
        self.router
            .ready()
            .await
            .unwrap()
            .call(request)
            .await
            .unwrap()
    }

    async fn body_to_string(body: Body) -> String {
        let body = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        String::from_utf8(body.to_vec()).unwrap()
    }
}

struct TestUser {
    username: String,
    password: String,
    cookies: Vec<String>,
    invite_code: String,
}

impl TestUser {
    fn new(username: &str, password: &str, invite_code: &str) -> Self {
        Self {
            username: username.to_string(),
            password: password.to_string(),
            cookies: vec![],
            invite_code: invite_code.to_string(),
        }
    }
}

#[tokio::test]
async fn test_axum_get_routes_as_anonymous() {
    let mut fixture = TestFixture::new().await;

    let routes = [
        // Public routes
        ("/", StatusCode::OK),
        ("/account/register", StatusCode::OK),
        ("/account/login", StatusCode::OK),
        ("/account/logout", StatusCode::SEE_OTHER),
        ("/assets/robots.txt", StatusCode::OK),
        // Redirects
        ("/robots.txt", StatusCode::PERMANENT_REDIRECT),
        // Auth-only routes (will redirect to /account/login)
        ("/account/invites", StatusCode::SEE_OTHER),
        ("/account/profile", StatusCode::SEE_OTHER),
        ("/user/nbsp", StatusCode::SEE_OTHER),
        ("/post/new", StatusCode::SEE_OTHER),
        ("/post/view/1", StatusCode::SEE_OTHER),
        // Non-existent routes
        ("/test-404", StatusCode::NOT_FOUND),
    ];

    for (route, expected_status_code) in routes {
        let response = fixture.call_get(None, route).await;

        assert_eq!(
            response.status(),
            expected_status_code,
            "{route} expected {expected_status_code}"
        );

        if [StatusCode::SEE_OTHER, StatusCode::PERMANENT_REDIRECT].contains(&expected_status_code) {
            assert!(response.headers().get("location").is_some());
        }
    }
}

#[tokio::test]
async fn test_axum_routes_as_authed() {
    let mut fixture = TestFixture::new().await;

    let invite = {
        let mut txn = fixture.pool.begin().await.unwrap();
        let invite = Invite::create_new(-1, &mut txn).await.unwrap();
        txn.commit().await.unwrap();
        invite.invite_code.to_string()
    };

    let mut user_bear = TestUser::new("bear", "Password@123", &invite);

    // POST /account/register
    {
        let response = fixture
            .call_post_form(
                None,
                "/account/register",
                format!(
                    "username={}&password={}&confirm_password={}&invite={}",
                    user_bear.username,
                    user_bear.password,
                    user_bear.password,
                    user_bear.invite_code
                ),
            )
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert!(response.headers().get("set-cookie").is_some());
        let cookies = response
            .headers()
            .get_all("set-cookie")
            .into_iter()
            .map(|v| v.to_str().unwrap().to_string())
            .collect::<Vec<String>>();
        assert_eq!(cookies.len(), 2);

        // Fails to register with used invite code
        let response = fixture
            .call_post_form(
                None,
                "/account/register",
                format!(
                    "username={}&password={}&confirm_password={}&invite={}",
                    "bear2", user_bear.password, user_bear.password, user_bear.invite_code
                ),
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains("Your invite code is invalid or has already been used"));

        let new_invite_code = {
            let mut txn = fixture.pool.begin().await.unwrap();
            let invite = Invite::create_new(-1, &mut txn).await.unwrap();
            txn.commit().await.unwrap();
            invite.invite_code.to_string()
        };

        // Fails to register with used username
        let response = fixture
            .call_post_form(
                None,
                "/account/register",
                format!(
                    "username={}&password={}&confirm_password={}&invite={}",
                    user_bear.username, user_bear.password, user_bear.password, new_invite_code
                ),
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains("Your requested username is already in use"));

        // Fails to register with different passwords
        let response = fixture
            .call_post_form(
                None,
                "/account/register",
                format!(
                    "username={}&password={}&confirm_password={}&invite={}",
                    "bear2", "Password@123", "Password@456", new_invite_code
                ),
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains("Your submitted data does not match the format requirements"));

        // Fails to register with bad username format
        let response = fixture
            .call_post_form(
                None,
                "/account/register",
                format!(
                    "username={}&password={}&confirm_password={}&invite={}",
                    "bear 2", user_bear.password, user_bear.password, new_invite_code
                ),
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains("Your submitted data does not match the format requirements"));
    }

    // POST /account/login
    {
        let response = fixture
            .call_post_form(
                None,
                "/account/login",
                format!(
                    "username={}&password={}",
                    user_bear.username, user_bear.password
                ),
            )
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert!(response.headers().get("set-cookie").is_some());
        let mut cookies = response
            .headers()
            .get_all("set-cookie")
            .into_iter()
            .map(|v| v.to_str().unwrap().to_string())
            .collect::<Vec<String>>();
        assert_eq!(cookies.len(), 2);
        user_bear.cookies.append(&mut cookies);

        // Fails to login with incorrect password
        let response = fixture
            .call_post_form(
                None,
                "/account/login",
                "username=bear&password=NotPassword@123".to_string(),
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains("Incorrect username and password"));

        // Fails to login with non-existing user
        let response = fixture
            .call_post_form(
                None,
                "/account/login",
                "username=not%20exist&password=Password@123".to_string(),
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains("Incorrect username and password"));
    };

    // GET /user/{username}
    {
        // User exists
        let response = fixture
            .call_get(Some(&user_bear), &format!("/user/{}", user_bear.username))
            .await;
        assert_eq!(response.status(), StatusCode::OK);

        // User does not exist
        let response = fixture
            .call_get(Some(&user_bear), "/user/not%20exist")
            .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    // GET /account/invites
    {
        let response = fixture.call_get(Some(&user_bear), "/account/invites").await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    // POST /account/invites
    {
        // Set available invite count to 1
        let mut txn = fixture.pool.begin().await.unwrap();
        let settings = UserInviteSettings::get_by_user_id(1, &fixture.pool)
            .await
            .unwrap();
        UserInviteSettings::save_invite_count(settings.setting_id, 1, &mut txn)
            .await
            .unwrap();
        txn.commit().await.unwrap();

        // Then the first POST will work, as we have 1 code available to generate
        let response = fixture
            .call_post_form(Some(&user_bear), "/account/invites", "".to_string())
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);

        // And the second POST will fail, as we then do not have codes left
        let response = fixture
            .call_post_form(Some(&user_bear), "/account/invites", "".to_string())
            .await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    // // GET /post/view/1
    {
        // Check that no post exists for ID 1
        let response = fixture.call_get(Some(&user_bear), "/post/view/1").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    // // GET /post/new
    {
        let response = fixture.call_get(Some(&user_bear), "/post/new").await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains(r#"<form action="/post/new" method="post" class="form">"#));
    }

    // POST /post/new
    {
        // Create a new post
        let response = fixture
            .call_post_form(
                Some(&user_bear),
                "/post/new",
                "title=Test 1 Title&markdown=**Test** 1 *Markdown*".to_string(),
            )
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers().get("Location").unwrap(), "/post/view/1");

        // Fails to create a post with no markdown
        let response = fixture
            .call_post_form(
                Some(&user_bear),
                "/post/new",
                "title=Test 2 Title&markdown=".to_string(),
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Fails to create a post with no title
        let response = fixture
            .call_post_form(
                Some(&user_bear),
                "/post/new",
                "title=&markdown=**Test** 3 *Markdown*".to_string(),
            )
            .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    // GET /post/view/1
    {
        // The post should now exist
        let response = fixture.call_get(Some(&user_bear), "/post/view/1").await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains("<p><strong>Test</strong> 1 <em>Markdown</em></p>"));
    }

    // GET /
    {
        // The post should also exist on the home page post listing
        let response = fixture.call_get(Some(&user_bear), "/").await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = TestFixture::body_to_string(response.into_body()).await;
        assert!(body.contains(r#"<h2 class="post-title">"#));
        assert!(body.contains(r#"<a class="no-underline" href="/post/view/1">Test 1 Title</a>"#));
    }
}
