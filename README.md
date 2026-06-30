# Проект Блога

Rust-воркспейс с четырьмя крейтами:

- `blog-server`: HTTP API на Actix Web на порту `8080`, gRPC API на tonic на порту `50051`, хранение данных в PostgreSQL через `sqlx`, JWT-аутентификация и хеширование паролей через Argon2.
- `blog-client`: общая асинхронная клиентская библиотека с HTTP и gRPC транспортами.
- `blog-cli`: CLI-клиент, построенный поверх `blog-client`.
- `blog-wasm`: WASM-обертка для браузера, которая напрямую обращается к HTTP API.

## Требования

- стабильная версия Rust
- PostgreSQL
- `wasm-pack` для браузерной сборки

`protoc` поставляется через вендорную build-зависимость, поэтому отдельно устанавливать protobuf-компилятор не нужно.

## Настройка Сервера

Создайте базу данных и скопируйте пример файла окружения:

```bash
createdb blog_db
cp blog-server/.env.example blog-server/.env
```

Отредактируйте `blog-server/.env`:

```env
DATABASE_URL=postgres://user:password@localhost:5432/blog_db
JWT_SECRET=use-a-long-random-secret-with-at-least-32-characters
HTTP_ADDR=0.0.0.0:8080
GRPC_ADDR=0.0.0.0:50051
```

Запустите сервер:

```bash
cd blog-server
cargo run --bin blog-server
```

Миграции из `blog-server/migrations` применяются автоматически при старте сервера.

## Сборка

Из корня воркспейса:

```bash
cargo build --workspace
```

Сборка WASM-пакета:

```bash
wasm-pack build blog-wasm --target web
python3 -m http.server 8000
```

После этого откройте `http://localhost:8000`.

## Примеры HTTP

Регистрация:

```bash
curl -X POST http://localhost:8080/api/auth/register \
  -H 'content-type: application/json' \
  -d '{"username":"ivan","email":"ivan@example.com","password":"secret123"}'
```

Вход:

```bash
curl -X POST http://localhost:8080/api/auth/login \
  -H 'content-type: application/json' \
  -d '{"username":"ivan","password":"secret123"}'
```

Создание поста:

```bash
curl -X POST http://localhost:8080/api/posts \
  -H 'content-type: application/json' \
  -H "authorization: Bearer $TOKEN" \
  -d '{"title":"Мой первый пост","content":"Привет из Rust"}'
```

Список постов:

```bash
curl 'http://localhost:8080/api/posts?limit=20&offset=0'
```

## Примеры CLI

По умолчанию используется HTTP-транспорт:

```bash
cargo run -p blog-cli -- register --username ivan --email ivan@example.com --password secret123
cargo run -p blog-cli -- login --username ivan --password secret123
cargo run -p blog-cli -- create --title "Мой первый пост" --content "Привет"
cargo run -p blog-cli -- get --id 1
cargo run -p blog-cli -- update --id 1 --title "Обновленный заголовок" --content "Обновленный текст"
cargo run -p blog-cli -- delete --id 1
cargo run -p blog-cli -- list --limit 20 --offset 0
```

Для gRPC используйте глобальный флаг:

```bash
cargo run -p blog-cli -- --grpc create --title "gRPC пост" --content "Создано через tonic"
```

Можно указать свой адрес сервера:

```bash
cargo run -p blog-cli -- --server http://localhost:8080 list
cargo run -p blog-cli -- --grpc --server http://localhost:50051 list
```

CLI сохраняет JWT-токен в `.blog_token` после команд `register` или `login`.

## Краткое Описание API

Публичные HTTP-маршруты:

- `POST /api/auth/register`
- `POST /api/auth/login`
- `GET /api/posts`
- `GET /api/posts/{id}`

Защищенные HTTP-маршруты:

- `POST /api/posts`
- `PUT /api/posts/{id}`
- `DELETE /api/posts/{id}`

gRPC-сервис `BlogService` предоставляет унарные методы `Register`, `Login`, `CreatePost`, `GetPost`, `UpdatePost`, `DeletePost` и `ListPosts`. Для защищенных gRPC-вызовов ожидаются метаданные:

```text
authorization: Bearer <token>
```
