//! The protocol of accounts, as every service gets it, against a stand-in GitHub.

use std::{sync::Arc, time::Duration};

use axum::{Router, middleware::from_fn_with_state, routing::get};
use ev_lib::{
	accounts::{AccountView, Broken, SignedIn},
	accounts_server::{
		self as acc, Accounts, Binding, Brokered, Config, Custody, Directory, Flights, GitHub, Grants, Kept, Proven, Providers, Refusal, Seal, SealError, Sessions, StandIn, User, cli,
		store::{Memory, Sqlite},
	},
};
use reqwest::{StatusCode, header};

const COOKIES: &str = "test";

fn ann() -> User {
	User {
		id: 1,
		login: "ann".into(),
		name: Some("Ann".into()),
		email: None,
		access_token: None,
	}
}

fn seal() -> Seal {
	Seal::from_bytes(&[7; 32]).expect("32 bytes")
}

/// Signs in whoever GitHub proves, keeping their grant.
struct Dir {
	custody: Custody<GitHub, Memory>,
}

impl Directory for Dir {
	type Payload = String;

	async fn admit(&self, proven: Proven) -> Result<Result<String, Refusal>, acc::Error> {
		let Proven::GitHub { identity, grant } = proven else { return Ok(Err(Refusal("provider"))) };
		self.custody.keep(&identity.subject, &identity, &grant).await?;
		Ok(Ok(identity.subject))
	}

	async fn view(&self, account: &String) -> Result<SignedIn, acc::Error> {
		let held = self.custody.held(account).await?.expect("a signed-in account keeps its grant");
		Ok(SignedIn {
			name: held.name,
			handle: format!("@{}", held.login.expect("GitHub names its people")),
			manage: None,
			connections: Vec::new(),
		})
	}
}

struct Service {
	github: StandIn,
	accounts: Arc<Accounts<Dir, Sqlite>>,
	origin: String,
	http: reqwest::Client,
}

impl Service {
	fn custody(&self) -> &Custody<GitHub, Memory> {
		&self.accounts.directory().custody
	}

	/// A whole sign-in in a browser: the session cookie it ends with.
	async fn sign_in(&self, landing: &str) -> String {
		let out = self.http.get(format!("{}/auth/login/github?return_to={landing}", self.origin)).send().await.unwrap();
		assert_eq!(out.status(), StatusCode::SEE_OTHER);
		let tx = cookie(&out, "oauth_tx").expect("a sign-in in flight is the browser's");
		let at_github = location(&out);
		let back = self.http.get(at_github).send().await.unwrap();
		let callback = location(&back);
		let landed = self.http.get(callback).header(header::COOKIE, format!("{COOKIES}_oauth_tx={tx}")).send().await.unwrap();
		assert_eq!(landed.status(), StatusCode::OK, "a callback lands through a page of the origin's");
		let session = cookie(&landed, "session").expect("a sign-in opens a session");
		assert!(landed.text().await.unwrap().contains(&format!("url={landing}")), "it lands where it began");
		session
	}

	async fn view(&self, auth: (header::HeaderName, String)) -> AccountView {
		self.http
			.get(format!("{}/auth/account", self.origin))
			.header(auth.0, auth.1)
			.send()
			.await
			.unwrap()
			.json()
			.await
			.unwrap()
	}
}

fn cookie(response: &reqwest::Response, what: &str) -> Option<String> {
	response
		.headers()
		.get_all(header::SET_COOKIE)
		.iter()
		.filter_map(|v| v.to_str().ok()?.split(';').next()?.split_once('='))
		.find(|(name, value)| *name == format!("{COOKIES}_{what}") && !value.is_empty())
		.map(|(_, value)| value.to_owned())
}

fn location(response: &reqwest::Response) -> String {
	response.headers().get(header::LOCATION).expect("a redirect").to_str().unwrap().to_owned()
}

/// `body` beside a stand-in GitHub and the service's accounts, both served until it ends.
async fn with_service<F: Future<Output = ()>>(body: impl FnOnce(Arc<Service>) -> F) {
	let (github, serving_github) = StandIn::bind().await.unwrap();
	github.signs_in(ann());
	let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
	let origin = format!("http://{}", listener.local_addr().unwrap());
	let dir = tempfile::tempdir().unwrap();
	let store = Sqlite::open(&dir.path().join("accounts.sqlite")).await.unwrap();
	let custody = Custody::new(github.github(), Memory::default(), seal(), Flights::local("grant", Duration::from_secs(5)));
	let accounts = Accounts::new(
		Config {
			origin: origin.clone(),
			providers: Providers {
				github: Some(github.github()),
				google: None,
			},
			cookies: COOKIES,
			session_ttl: Duration::from_secs(3600),
			brand: "Test service",
		},
		Dir { custody },
		store,
	);
	let app: Router = accounts.router().merge(
		Router::new()
			.route("/api/x", get(|| async { "served" }))
			.layer(from_fn_with_state(accounts.clone(), Accounts::<Dir, Sqlite>::gate)),
	);
	let service = Arc::new(Service {
		github,
		accounts,
		origin,
		http: reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap(),
	});
	tokio::select! {
		served = serving_github => panic!("the stand-in stopped: {served:?}"),
		served = axum::serve(listener, app) => panic!("the service stopped: {served:?}"),
		() = body(service) => {}
	}
}

#[tokio::test]
async fn a_sign_in_through_github_opens_a_session_of_its_account() {
	with_service(async |s| {
		let session = s.sign_in("/board").await;
		let view = s.view((header::COOKIE, format!("{COOKIES}_session={session}"))).await;
		let AccountView::SignedIn(signed) = view else { panic!("signed in, got {view:?}") };
		assert_eq!(signed.handle, "@ann");
		assert_eq!(
			s.view((header::COOKIE, String::new())).await,
			AccountView::SignedOut {
				sign_in: vec![ev_lib::accounts::Offer {
					provider: ev_lib::accounts::Provider::GitHub,
					href: "/auth/login/github".into()
				}]
			}
		);
	})
	.await;
}

#[tokio::test]
async fn a_state_or_provider_mismatch_is_refused() {
	with_service(async |s| {
		for tamper in [|cb: String| cb.replace("state=", "state=x"), |cb: String| cb.replace("/callback/github", "/callback/google")] {
			let out = s.http.get(format!("{}/auth/login/github?return_to=/board", s.origin)).send().await.unwrap();
			let tx = cookie(&out, "oauth_tx").unwrap();
			let callback = location(&s.http.get(location(&out)).send().await.unwrap());
			let landed = s.http.get(tamper(callback)).header(header::COOKIE, format!("{COOKIES}_oauth_tx={tx}")).send().await.unwrap();
			assert_eq!(cookie(&landed, "session"), None, "no session");
			assert!(landed.text().await.unwrap().contains("auth_error=invalid"));
		}
	})
	.await;
}

#[tokio::test]
async fn one_refresh_however_many_ask() {
	with_service(async |s| {
		s.github.ttl(60, 3600 * 24);
		s.sign_in("/").await;
		s.github.ttl(3600, 3600 * 24);
		let ann = "1".to_owned();
		let asks = (0..8).map(|_| s.custody().token(&ann, false));
		let tokens: Vec<String> = futures::future::join_all(asks)
			.await
			.into_iter()
			.map(|t| match t.unwrap() {
				Brokered::Token { access_token, .. } => access_token,
				_ => panic!("an active grant hands out a token"),
			})
			.collect();
		assert_eq!(s.github.refreshes(), 1);
		assert!(tokens.windows(2).all(|w| w[0] == w[1]), "every ask got the one refreshed token");
	})
	.await;
}

#[tokio::test]
async fn revoked_and_expired_grants_turn_broken() {
	with_service(async |s| {
		s.sign_in("/").await;
		s.github.revoke(1);
		assert!(matches!(s.custody().token(&"1".to_owned(), true).await.unwrap(), Brokered::Broken(Broken::Revoked)));
		let held = s.custody().held(&"1".to_owned()).await.unwrap().unwrap();
		assert_eq!(held.state_at(i64::MIN), ev_lib::accounts::ConnectionState::Broken(Broken::Revoked), "written, not only answered");

		s.github.ttl(3600, 0);
		s.sign_in("/").await;
		assert!(matches!(s.custody().token(&"1".to_owned(), false).await.unwrap(), Brokered::Broken(Broken::Expired)));
	})
	.await;
}

#[tokio::test]
async fn a_sealed_value_opens_only_under_its_own_binding() {
	struct Row(&'static [u8]);
	enum Secret {}
	impl Binding for Row {
		type Kind = Secret;

		fn aad(&self) -> Vec<u8> {
			[b"test.row".as_slice(), self.0].concat()
		}
	}
	let sealed = seal().seal(&Row(b"a"), b"secret");
	assert_eq!(seal().open(&Row(b"a"), &sealed).unwrap(), b"secret");
	assert!(matches!(seal().open(&Row(b"b"), &sealed), Err(SealError::Unopened(_))), "another binding");
	assert!(
		matches!(Seal::from_bytes(&[8; 32]).unwrap().open(&Row(b"a"), &sealed), Err(SealError::Unopened(_))),
		"another key"
	);

	with_service(async |s| {
		s.sign_in("/").await;
		let held = s.custody().held(&"1".to_owned()).await.unwrap().unwrap();
		let moved = Kept {
			subject: held.subject.clone(),
			grant: held.grant().unwrap().clone(),
			profile: None,
		};
		Grants::<GitHub>::keep(s.custody().grants(), &"2".to_owned(), moved, 0).await.unwrap();
		assert!(
			matches!(s.custody().token(&"2".to_owned(), false).await, Err(acc::Error::Seal(SealError::Unopened(_)))),
			"a grant copied onto another account does not open"
		);
	})
	.await;
}

fn ask(verifier: &acc::Verifier, redirect_uri: &str, method: &str) -> String {
	form_urlencoded::Serializer::new(String::new())
		.append_pair("redirect_uri", redirect_uri)
		.append_pair("state", "st")
		.append_pair("code_challenge", &verifier.challenge())
		.append_pair("code_challenge_method", method)
		.finish()
}

#[tokio::test]
async fn only_loopback_redirects_and_s256_are_taken() {
	with_service(async |s| {
		let session = format!("{COOKIES}_session={}", s.sign_in("/").await);
		let verifier = acc::Verifier::new();
		for (redirect, method, taken) in [
			("http://127.0.0.1:4000/cb", "S256", true),
			("http://[::1]:4000/cb", "S256", true),
			("http://localhost:4000/cb", "S256", false),
			("https://127.0.0.1:4000/cb", "S256", false),
			("http://127.0.0.1:0/cb", "S256", false),
			("http://127.0.0.1:4000/cb", "plain", false),
			("http://127.0.0.1:4000/c\\b", "S256", false),
		] {
			let page = s
				.http
				.get(format!("{}/auth/cli?{}", s.origin, ask(&verifier, redirect, method)))
				.header(header::COOKIE, &session)
				.send()
				.await
				.unwrap();
			assert_eq!(page.status() == StatusCode::OK, taken, "{redirect} {method}");
		}
	})
	.await;
}

#[tokio::test]
async fn the_tool_page_is_signed_by_the_service_and_echoes_nothing_raw() {
	with_service(async |s| {
		let session = format!("{COOKIES}_session={}", s.sign_in("/").await);
		let verifier = acc::Verifier::new();
		let query = form_urlencoded::Serializer::new(String::new())
			.append_pair("redirect_uri", "http://127.0.0.1:4000/cb")
			.append_pair("state", "x\"><i>")
			.append_pair("code_challenge", &verifier.challenge())
			.append_pair("code_challenge_method", "S256")
			.finish();
		let page = s.http.get(format!("{}/auth/cli?{query}", s.origin)).header(header::COOKIE, &session).send().await.unwrap();
		assert_eq!(page.status(), StatusCode::OK);
		let html = page.text().await.unwrap();
		assert!(html.contains("Test service"), "{html}");
		assert!(html.contains("<b>@ann</b>"), "{html}");
		assert!(html.contains(r#"value="x&quot;&gt;&lt;i&gt;""#), "{html}");
		assert!(!html.contains("<i>"), "{html}");
	})
	.await;
}

#[tokio::test]
async fn a_code_is_spent_once_and_a_replay_ends_what_it_opened() {
	with_service(async |s| {
		let session = format!("{COOKIES}_session={}", s.sign_in("/").await);
		let verifier = acc::Verifier::new();
		let confirmed = s
			.http
			.post(format!("{}/auth/cli", s.origin))
			.header(header::COOKIE, &session)
			.form(&[("redirect_uri", "http://127.0.0.1:4000/cb"), ("state", "st"), ("code_challenge", &verifier.challenge())])
			.send()
			.await
			.unwrap();
		let back = location(&confirmed);
		let code = back.split_once("code=").unwrap().1.split('&').next().unwrap().to_owned();
		let redeem = async || {
			s.http
				.post(format!("{}/auth/cli/token", s.origin))
				.json(&serde_json::json!({ "code": code, "code_verifier": verifier.as_str() }))
				.send()
				.await
				.unwrap()
		};
		let opened: serde_json::Value = redeem().await.json().await.unwrap();
		let tool = (header::AUTHORIZATION, format!("Bearer {}", opened["session"].as_str().unwrap()));
		assert!(matches!(s.view(tool.clone()).await, AccountView::SignedIn(_)));
		assert_eq!(redeem().await.status(), StatusCode::BAD_REQUEST, "spent once");
		assert!(matches!(s.view(tool).await, AccountView::SignedOut { .. }), "the replay ended the session it opened");
	})
	.await;
}

#[tokio::test]
async fn a_tool_signs_in_through_the_browser_and_acts_as_its_account() {
	with_service(async |s| {
		let session = format!("{COOKIES}_session={}", s.sign_in("/").await);
		let refused = s.http.get(format!("{}/api/x", s.origin)).bearer_auth("-").send().await.unwrap();
		assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
		let authorize = cli::authorization_uri(&refused).expect("a 401 names where to sign in");
		assert_eq!(authorize, format!("{}/auth/cli", s.origin));

		let (sent, opened) = tokio::sync::oneshot::channel::<String>();
		let browser = async {
			let page = opened.await.unwrap();
			assert_eq!(s.http.get(&page).header(header::COOKIE, &session).send().await.unwrap().status(), StatusCode::OK);
			let query: Vec<(String, String)> = form_urlencoded::parse(page.split_once('?').unwrap().1.as_bytes()).into_owned().collect();
			let field = |k: &str| query.iter().find(|(n, _)| n == k).unwrap().1.clone();
			let form = [("redirect_uri", field("redirect_uri")), ("state", field("state")), ("code_challenge", field("code_challenge"))];
			let confirmed = s.http.post(format!("{}/auth/cli", s.origin)).header(header::COOKIE, &session).form(&form).send().await.unwrap();
			s.http.get(location(&confirmed)).send().await.unwrap();
		};
		let (tool_session, ()) = tokio::join!(cli::sign_in(&s.http, &authorize, |page| sent.send(page.to_owned()).unwrap()), browser);
		let acted = s.http.get(format!("{}/api/x", s.origin)).bearer_auth(tool_session.unwrap()).send().await.unwrap();
		assert_eq!(acted.text().await.unwrap(), "served");
	})
	.await;
}

/// Two processes renew one session: the renewal runs once.
#[tokio::test]
#[ignore = "needs REDIS_URL"]
async fn two_processes_rotate_a_session_once() {
	let url = std::env::var("REDIS_URL").expect("REDIS_URL names the Redis this runs against");
	let process = async || {
		let conn = redis::Client::open(url.as_str()).unwrap().get_connection_manager().await.unwrap();
		Sessions::<u32, _>::new(
			acc::store::Redis::new(conn.clone()),
			Flights::shared("session", Duration::from_secs(10), conn),
			acc::Cookies::new(COOKIES, false, acc::Csrf::DoubleSubmit),
		)
	};
	let (a, b) = (process().await, process().await);
	let hour = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 + 3600;
	let opened = a.open(0, hour()).await.unwrap();
	let renewals = std::sync::atomic::AtomicUsize::new(0);
	let renew = async |sessions: &Sessions<u32, acc::store::Redis>| {
		sessions
			.renew(
				&opened.id,
				|s| s.payload == 0,
				async |payload, _next| {
					renewals.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
					tokio::time::sleep(Duration::from_millis(200)).await;
					Ok(acc::Renewed::Stored {
						payload: payload + 1,
						expires_at: hour(),
					})
				},
			)
			.await
	};
	let (x, y) = tokio::join!(renew(&a), renew(&b));
	assert_eq!(renewals.into_inner(), 1);
	assert_eq!((x.unwrap().unwrap().payload, y.unwrap().unwrap().payload), (1, 1));
}
