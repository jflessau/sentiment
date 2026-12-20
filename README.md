# sentiment

A minimal reaction backend for your SSG blog.

## Features

- Customize reactions
- Embed it via iframe

👉 [Demo](https://jflessau.com/dev/reactions)

## Usage

Rename `.env.example` to `.env` and alter the vars if you like:

| Var        | Default              | Description               |
| ---------- | -------------------- | ------------------------- |
| RUST_LOG   | warn,sentiment=debug | Log level                 |
| HOST       | `0.0.0.0`            | Server host               |
| PORT       | 1313                 | Server port               |
| DB_FILE    | `data/turso.db`      | Path to database file     |
| SENTIMENTS | `👍, 👎, 👋, 🚀`     | Comma separated reactions |

Run it via `cargo run` and embed it in your blog like this:

```
<iframe style="border: none; width: 100%; height: 6rem;"
        src="http://localhost:1313/sentiments/test"
        title="sentiments">
</iframe>
```

or open the http://HOST:PORT/example page in your browser to see what it can look like.

**Note:** This service sets a cookie to remember who reacted to what.  
If your blog sits on `example.com`, route `example.com/sentiments` to this service. Subdomains are normally also considered same-site by browsers.
