//! Fakes nomeados das portas do app (`services`) e um server HTTP de resposta fixa.

mod scripted_library;

use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use daidalos_api::auth::{LoginRequest, LoginResponse, SessionUser};
use daidalos_api::library::UnixMillis;
use daidalos_core::document::{LayerId, ShapeId};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use crate::i18n::relative_time::UtcOffset;
use crate::services::{
    AuthApi, AuthFailure, AuthFuture, CredentialError, CredentialOperation, CredentialStore,
    IdSource, ServerUrl, SessionToken, WallClock,
};

pub(crate) use scripted_library::{LibraryCall, ScriptedLibraryRepository};

/// Cofre em memória; `failing()` recusa toda operação como um cofre fora do ar.
#[derive(Debug, Default)]
pub(crate) struct InMemoryCredentialStore {
    token: Mutex<Option<SessionToken>>,
    failing: bool,
}

impl InMemoryCredentialStore {
    pub(crate) fn failing() -> Self {
        Self {
            token: Mutex::new(None),
            failing: true,
        }
    }

    fn refuse_if_failing(&self, operation: CredentialOperation) -> Result<(), CredentialError> {
        if !self.failing {
            return Ok(());
        }
        Err(CredentialError {
            operation,
            reason: String::from("fake vault offline"),
        })
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<SessionToken>> {
        self.token.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl CredentialStore for InMemoryCredentialStore {
    fn load(&self) -> Result<Option<SessionToken>, CredentialError> {
        self.refuse_if_failing(CredentialOperation::Load)?;
        Ok(self.slot().clone())
    }

    fn save(&self, token: &SessionToken) -> Result<(), CredentialError> {
        self.refuse_if_failing(CredentialOperation::Save)?;
        *self.slot() = Some(token.clone());
        Ok(())
    }

    fn clear(&self) -> Result<(), CredentialError> {
        self.refuse_if_failing(CredentialOperation::Clear)?;
        *self.slot() = None;
        Ok(())
    }
}

/// Uma chamada recebida pelo [`ScriptedAuthApi`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AuthCall {
    Login { username: String, remember: bool },
    Me(SessionToken),
    Logout(SessionToken),
}

/// [`AuthApi`] de respostas em fila por chamada; fila vazia responde `Unexpected`.
#[derive(Debug, Default)]
pub(crate) struct ScriptedAuthApi {
    logins: Mutex<VecDeque<Result<LoginResponse, AuthFailure>>>,
    mes: Mutex<VecDeque<Result<SessionUser, AuthFailure>>>,
    logouts: Mutex<VecDeque<Result<(), AuthFailure>>>,
    calls: Mutex<Vec<AuthCall>>,
}

impl ScriptedAuthApi {
    pub(crate) fn with_login(self, answer: Result<LoginResponse, AuthFailure>) -> Self {
        lock(&self.logins).push_back(answer);
        self
    }

    pub(crate) fn with_me(self, answer: Result<SessionUser, AuthFailure>) -> Self {
        lock(&self.mes).push_back(answer);
        self
    }

    pub(crate) fn with_logout(self, answer: Result<(), AuthFailure>) -> Self {
        lock(&self.logouts).push_back(answer);
        self
    }

    pub(crate) fn calls(&self) -> Vec<AuthCall> {
        lock(&self.calls).clone()
    }

    fn answer<T>(
        &self,
        call: AuthCall,
        queue: &Mutex<VecDeque<Result<T, AuthFailure>>>,
    ) -> Result<T, AuthFailure> {
        lock(&self.calls).push(call);
        lock(queue)
            .pop_front()
            .unwrap_or(Err(AuthFailure::Unexpected))
    }
}

impl AuthApi for ScriptedAuthApi {
    fn login<'a>(&'a self, request: &'a LoginRequest) -> AuthFuture<'a, LoginResponse> {
        let call = AuthCall::Login {
            username: request.username().to_owned(),
            remember: request.remember(),
        };
        let answer = self.answer(call, &self.logins);
        Box::pin(async move { answer })
    }

    fn me<'a>(&'a self, token: &'a SessionToken) -> AuthFuture<'a, SessionUser> {
        let answer = self.answer(AuthCall::Me(token.clone()), &self.mes);
        Box::pin(async move { answer })
    }

    fn logout<'a>(&'a self, token: &'a SessionToken) -> AuthFuture<'a, ()> {
        let answer = self.answer(AuthCall::Logout(token.clone()), &self.logouts);
        Box::pin(async move { answer })
    }
}

/// Relógio parado num instante, em UTC salvo `in_offset`; `advance` anda
/// para frente sem dormir.
#[derive(Debug)]
pub(crate) struct FixedWallClock {
    now: Mutex<UnixMillis>,
    offset: UtcOffset,
}

impl FixedWallClock {
    pub(crate) fn at(now: UnixMillis) -> Self {
        Self {
            now: Mutex::new(now),
            offset: UtcOffset::UTC,
        }
    }

    pub(crate) fn in_offset(self, offset: UtcOffset) -> Self {
        Self { offset, ..self }
    }

    pub(crate) fn advance(&self, millis: i64) {
        let mut now = lock(&self.now);
        *now = UnixMillis::new(now.get() + millis);
    }
}

impl WallClock for FixedWallClock {
    fn now(&self) -> UnixMillis {
        *lock(&self.now)
    }

    fn offset(&self) -> UtcOffset {
        self.offset
    }
}

/// [`IdSource`] previsível: camadas e formas dividem um contador, então
/// `layer_id`, `shape_id`, `layer_id` dão `…0001`, `…0002`, `…0003`.
#[derive(Debug, Default)]
pub(crate) struct SequentialIdSource {
    issued: AtomicU64,
}

impl SequentialIdSource {
    fn next_uuid(&self) -> uuid::Uuid {
        let issued = self.issued.fetch_add(1, Ordering::Relaxed);
        uuid::Uuid::from_u128(u128::from(issued) + 1)
    }
}

impl IdSource for SequentialIdSource {
    fn layer_id(&self) -> LayerId {
        LayerId::from_uuid(self.next_uuid())
    }

    fn shape_id(&self) -> ShapeId {
        ShapeId::from_uuid(self.next_uuid())
    }

    fn wall_id(&self) -> daidalos_core::document::WallId {
        daidalos_core::document::WallId::from_uuid(self.next_uuid())
    }

    fn opening_id(&self) -> daidalos_core::document::OpeningId {
        daidalos_core::document::OpeningId::from_uuid(self.next_uuid())
    }

    fn light_id(&self) -> daidalos_core::document::LightId {
        daidalos_core::document::LightId::from_uuid(self.next_uuid())
    }

    fn area_id(&self) -> daidalos_core::document::AreaId {
        daidalos_core::document::AreaId::from_uuid(self.next_uuid())
    }

    fn object_id(&self) -> daidalos_core::document::ObjectId {
        daidalos_core::document::ObjectId::from_uuid(self.next_uuid())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Server HTTP de teste em `127.0.0.1:0`: atende uma conexão com a resposta
/// fixa e devolve o texto da requisição recebida.
pub(crate) struct CannedHttpServer {
    url: ServerUrl,
    request: JoinHandle<io::Result<String>>,
}

impl CannedHttpServer {
    pub(crate) async fn answering(status_line: &str, body: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let url = ServerUrl::parse(&format!("http://127.0.0.1:{port}")).unwrap();
        let response = format!(
            "HTTP/1.1 {status_line}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        let request = tokio::spawn(answer_once(listener, response));
        Self { url, request }
    }

    pub(crate) fn url(&self) -> ServerUrl {
        self.url.clone()
    }

    pub(crate) async fn received_request(self) -> String {
        self.request.await.unwrap().unwrap()
    }
}

async fn answer_once(listener: TcpListener, response: String) -> io::Result<String> {
    let (mut stream, _) = listener.accept().await?;
    let request = read_request(&mut stream).await?;
    stream.write_all(response.as_bytes()).await?;
    stream.shutdown().await?;
    Ok(request)
}

async fn read_request(stream: &mut TcpStream) -> io::Result<String> {
    let mut received = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !request_complete(&received) {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        received.extend_from_slice(&chunk[..read]);
    }
    Ok(String::from_utf8_lossy(&received).into_owned())
}

fn request_complete(received: &[u8]) -> bool {
    let text = String::from_utf8_lossy(received);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let declared = head.lines().find_map(|line| {
        let lower = line.to_ascii_lowercase();
        lower
            .strip_prefix("content-length:")?
            .trim()
            .parse::<usize>()
            .ok()
    });
    body.len() >= declared.unwrap_or(0)
}

/// Endereço de uma porta local que acabou de fechar: conectar é recusado.
pub(crate) fn closed_server_url() -> ServerUrl {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    ServerUrl::parse(&format!("http://127.0.0.1:{port}")).unwrap()
}

#[cfg(test)]
mod tests {
    use daidalos_api::auth::UserRole;
    use daidalos_api::library::MapId;
    use daidalos_api::maps::SaveMapDocumentRequest;
    use daidalos_core::document::{DocumentName, MapDocument};

    use crate::services::{LibraryFailure, LibraryRepository};

    use super::*;

    fn mestre() -> SessionUser {
        SessionUser {
            id: String::from("u1"),
            username: String::from("mestre"),
            role: UserRole::Admin,
        }
    }

    #[tokio::test]
    async fn scripted_api_answers_in_order_and_records_calls() {
        let api = ScriptedAuthApi::default()
            .with_me(Err(AuthFailure::Offline))
            .with_me(Ok(mestre()));
        let token = SessionToken::new("t");
        assert_eq!(api.me(&token).await, Err(AuthFailure::Offline));
        assert_eq!(api.me(&token).await, Ok(mestre()));
        assert_eq!(api.me(&token).await, Err(AuthFailure::Unexpected));
        assert_eq!(api.calls(), vec![AuthCall::Me(token.clone()); 3]);
    }

    #[tokio::test]
    async fn scripted_api_records_login_and_logout() {
        let response = LoginResponse {
            token: String::from("t"),
            user: mestre(),
        };
        let api = ScriptedAuthApi::default()
            .with_login(Ok(response))
            .with_logout(Ok(()));
        let request = LoginRequest::new("mestre", "segredo", false).unwrap();
        assert_eq!(api.login(&request).await.unwrap().user, mestre());
        assert_eq!(api.logout(&SessionToken::new("t")).await, Ok(()));
        let login = AuthCall::Login {
            username: String::from("mestre"),
            remember: false,
        };
        assert_eq!(
            api.calls(),
            vec![login, AuthCall::Logout(SessionToken::new("t"))]
        );
    }

    #[test]
    fn fixed_clock_stays_until_advanced() {
        let clock = FixedWallClock::at(UnixMillis::new(1_000));
        assert_eq!(clock.now(), UnixMillis::new(1_000));
        clock.advance(86_400_000);
        assert_eq!(clock.now(), UnixMillis::new(86_401_000));
    }

    #[test]
    fn fixed_clock_is_utc_until_given_an_offset() {
        let brasilia = UtcOffset::from_minutes(-180).unwrap();
        assert_eq!(
            FixedWallClock::at(UnixMillis::new(0)).offset(),
            UtcOffset::UTC
        );
        let clock = FixedWallClock::at(UnixMillis::new(0)).in_offset(brasilia);
        assert_eq!(clock.offset(), brasilia);
    }

    #[test]
    fn sequential_ids_count_up_across_layers_and_shapes() {
        let ids = SequentialIdSource::default();
        let first = ids.layer_id().to_string();
        let second = ids.shape_id().to_string();
        let third = ids.layer_id().to_string();
        assert_eq!(first, "00000000-0000-0000-0000-000000000001");
        assert_eq!(second, "00000000-0000-0000-0000-000000000002");
        assert_eq!(third, "00000000-0000-0000-0000-000000000003");
    }

    #[tokio::test]
    async fn scripted_library_records_the_saved_doc_version() {
        let name = DocumentName::new("Cripta").unwrap();
        let request = SaveMapDocumentRequest::new(3, MapDocument::new(name));
        let repository = ScriptedLibraryRepository::default()
            .with_save_map_document(Err(LibraryFailure::DocumentTooLarge));
        let id = MapId::new("m1");
        let answer = repository
            .save_map_document(&SessionToken::new("t"), &id, &request)
            .await;
        assert_eq!(answer.unwrap_err(), LibraryFailure::DocumentTooLarge);
        assert_eq!(
            repository.calls(),
            vec![LibraryCall::SaveMapDocument(id, 3)]
        );
    }

    #[test]
    fn request_complete_waits_for_declared_body() {
        assert!(!request_complete(
            b"POST / HTTP/1.1\r\ncontent-length: 4\r\n\r\nab"
        ));
        assert!(request_complete(
            b"POST / HTTP/1.1\r\nContent-Length: 4\r\n\r\nabcd"
        ));
        assert!(request_complete(b"GET / HTTP/1.1\r\n\r\n"));
    }
}
