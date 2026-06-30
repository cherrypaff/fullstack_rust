#[cfg(target_arch = "wasm32")]
mod wasm_app {
    use gloo_net::http::{Request, Response};
    use serde::de::DeserializeOwned;
    use serde::{Deserialize, Serialize};
    use wasm_bindgen::prelude::*;

    const DEFAULT_SERVER_URL: &str = "http://127.0.0.1:8080";
    const TOKEN_KEY: &str = "blog_token";

    #[derive(Debug, Serialize)]
    struct RegisterRequest {
        username: String,
        email: String,
        password: String,
    }

    #[derive(Debug, Serialize)]
    struct LoginRequest {
        username: String,
        password: String,
    }

    #[derive(Debug, Serialize)]
    struct CreatePostRequest {
        title: String,
        content: String,
    }

    #[derive(Debug, Serialize)]
    struct UpdatePostRequest {
        title: String,
        content: String,
    }

    #[derive(Debug, Deserialize, Serialize)]
    struct AuthResponse {
        token: String,
        user: User,
    }

    #[derive(Debug, Deserialize, Serialize)]
    struct User {
        id: i64,
        username: String,
        email: String,
        created_at: String,
    }

    #[derive(Debug, Deserialize, Serialize)]
    struct Post {
        id: i64,
        title: String,
        content: String,
        author_id: i64,
        created_at: String,
        updated_at: String,
    }

    #[derive(Debug, Deserialize, Serialize)]
    struct ListPostsResponse {
        posts: Vec<Post>,
        total: i64,
        limit: i64,
        offset: i64,
    }

    #[wasm_bindgen]
    pub struct BlogApp {
        server_url: String,
        token: Option<String>,
    }

    #[wasm_bindgen]
    impl BlogApp {
        #[wasm_bindgen(constructor)]
        pub fn new() -> Self {
            Self {
                server_url: DEFAULT_SERVER_URL.to_string(),
                token: get_token_from_storage(),
            }
        }

        #[wasm_bindgen]
        pub fn with_server_url(server_url: String) -> Self {
            Self {
                server_url: trim_trailing_slash(server_url),
                token: get_token_from_storage(),
            }
        }

        #[wasm_bindgen]
        pub fn set_server_url(&mut self, server_url: String) {
            self.server_url = trim_trailing_slash(server_url);
        }

        #[wasm_bindgen]
        pub fn is_authenticated(&self) -> bool {
            self.token.is_some()
        }

        #[wasm_bindgen]
        pub fn logout(&mut self) -> Result<(), JsValue> {
            self.token = None;
            remove_token_from_storage()
        }

        #[wasm_bindgen]
        pub async fn register(
            &mut self,
            username: String,
            email: String,
            password: String,
        ) -> Result<JsValue, JsValue> {
            validate_non_empty("username", &username)?;
            validate_non_empty("email", &email)?;
            validate_non_empty("password", &password)?;

            let response: AuthResponse = parse_response(
                Request::post(&self.url("/api/auth/register"))
                    .json(&RegisterRequest {
                        username,
                        email,
                        password,
                    })
                    .map_err(js_error)?
                    .send()
                    .await
                    .map_err(js_error)?,
            )
            .await?;

            self.store_token(response.token.clone())?;
            serde_wasm_bindgen::to_value(&response).map_err(js_error)
        }

        #[wasm_bindgen]
        pub async fn login(
            &mut self,
            username: String,
            password: String,
        ) -> Result<JsValue, JsValue> {
            validate_non_empty("username", &username)?;
            validate_non_empty("password", &password)?;

            let response: AuthResponse = parse_response(
                Request::post(&self.url("/api/auth/login"))
                    .json(&LoginRequest { username, password })
                    .map_err(js_error)?
                    .send()
                    .await
                    .map_err(js_error)?,
            )
            .await?;

            self.store_token(response.token.clone())?;
            serde_wasm_bindgen::to_value(&response).map_err(js_error)
        }

        #[wasm_bindgen]
        pub async fn load_posts(&self) -> Result<JsValue, JsValue> {
            let response: ListPostsResponse = parse_response(
                Request::get(&self.url("/api/posts"))
                    .send()
                    .await
                    .map_err(js_error)?,
            )
            .await?;

            serde_wasm_bindgen::to_value(&response).map_err(js_error)
        }

        #[wasm_bindgen]
        pub async fn create_post(
            &self,
            title: String,
            content: String,
        ) -> Result<JsValue, JsValue> {
            validate_non_empty("title", &title)?;
            validate_non_empty("content", &content)?;
            let token = self.require_token()?;

            let response: Post = parse_response(
                Request::post(&self.url("/api/posts"))
                    .header("Authorization", &format!("Bearer {token}"))
                    .json(&CreatePostRequest { title, content })
                    .map_err(js_error)?
                    .send()
                    .await
                    .map_err(js_error)?,
            )
            .await?;

            serde_wasm_bindgen::to_value(&response).map_err(js_error)
        }

        #[wasm_bindgen]
        pub async fn update_post(
            &self,
            id: i64,
            title: String,
            content: String,
        ) -> Result<JsValue, JsValue> {
            validate_non_empty("title", &title)?;
            validate_non_empty("content", &content)?;
            let token = self.require_token()?;

            let response: Post = parse_response(
                Request::put(&self.url(&format!("/api/posts/{id}")))
                    .header("Authorization", &format!("Bearer {token}"))
                    .json(&UpdatePostRequest { title, content })
                    .map_err(js_error)?
                    .send()
                    .await
                    .map_err(js_error)?,
            )
            .await?;

            serde_wasm_bindgen::to_value(&response).map_err(js_error)
        }

        #[wasm_bindgen]
        pub async fn delete_post(&self, id: i64) -> Result<JsValue, JsValue> {
            let token = self.require_token()?;
            let response = Request::delete(&self.url(&format!("/api/posts/{id}")))
                .header("Authorization", &format!("Bearer {token}"))
                .send()
                .await
                .map_err(js_error)?;

            if (200..300).contains(&response.status()) {
                return Ok(JsValue::TRUE);
            }

            Err(response_error(response).await)
        }
    }

    impl BlogApp {
        fn url(&self, path: &str) -> String {
            format!("{}{}", self.server_url, path)
        }

        fn require_token(&self) -> Result<String, JsValue> {
            self.token
                .clone()
                .ok_or_else(|| JsValue::from_str("authentication is required"))
        }

        fn store_token(&mut self, token: String) -> Result<(), JsValue> {
            save_token_to_storage(&token)?;
            self.token = Some(token);
            Ok(())
        }
    }

    async fn parse_response<T>(response: Response) -> Result<T, JsValue>
    where
        T: DeserializeOwned,
    {
        if (200..300).contains(&response.status()) {
            return response.json::<T>().await.map_err(js_error);
        }

        Err(response_error(response).await)
    }

    async fn response_error(response: Response) -> JsValue {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        JsValue::from_str(&format!("HTTP {status}: {body}"))
    }

    fn validate_non_empty(field: &str, value: &str) -> Result<(), JsValue> {
        if value.trim().is_empty() {
            return Err(JsValue::from_str(&format!("{field} must not be empty")));
        }

        Ok(())
    }

    fn get_token_from_storage() -> Option<String> {
        web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .and_then(|storage| storage.get_item(TOKEN_KEY).ok().flatten())
            .filter(|token| !token.trim().is_empty())
    }

    fn save_token_to_storage(token: &str) -> Result<(), JsValue> {
        if let Some(storage) = web_sys::window()
            .ok_or_else(|| JsValue::from_str("window is unavailable"))?
            .local_storage()?
        {
            storage.set_item(TOKEN_KEY, token)?;
        }

        Ok(())
    }

    fn remove_token_from_storage() -> Result<(), JsValue> {
        if let Some(storage) = web_sys::window()
            .ok_or_else(|| JsValue::from_str("window is unavailable"))?
            .local_storage()?
        {
            storage.remove_item(TOKEN_KEY)?;
        }

        Ok(())
    }

    fn trim_trailing_slash(value: String) -> String {
        value.trim_end_matches('/').to_string()
    }

    fn js_error(error: impl std::fmt::Display) -> JsValue {
        JsValue::from_str(&error.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm_app::BlogApp;

#[cfg(not(target_arch = "wasm32"))]
pub struct BlogApp;

#[cfg(not(target_arch = "wasm32"))]
impl BlogApp {
    pub fn new() -> Self {
        Self
    }

    pub fn with_server_url(_server_url: String) -> Self {
        Self
    }

    pub fn set_server_url(&mut self, _server_url: String) {}

    pub fn is_authenticated(&self) -> bool {
        false
    }

    pub fn logout(&mut self) -> Result<(), wasm_bindgen::JsValue> {
        Ok(())
    }

    pub async fn register(
        &mut self,
        _username: String,
        _email: String,
        _password: String,
    ) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> {
        Err(native_target_error())
    }

    pub async fn login(
        &mut self,
        _username: String,
        _password: String,
    ) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> {
        Err(native_target_error())
    }

    pub async fn load_posts(&self) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> {
        Err(native_target_error())
    }

    pub async fn create_post(
        &self,
        _title: String,
        _content: String,
    ) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> {
        Err(native_target_error())
    }

    pub async fn update_post(
        &self,
        _id: i64,
        _title: String,
        _content: String,
    ) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> {
        Err(native_target_error())
    }

    pub async fn delete_post(
        &self,
        _id: i64,
    ) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> {
        Err(native_target_error())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for BlogApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn native_target_error() -> wasm_bindgen::JsValue {
    wasm_bindgen::JsValue::from_str("blog-wasm must be built for wasm32-unknown-unknown")
}
