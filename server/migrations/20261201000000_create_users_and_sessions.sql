-- Contas e sessões (spec §8). Os ids não têm DEFAULT: o server gera UUID v7.

CREATE TABLE users (
    id uuid PRIMARY KEY,
    username text NOT NULL,
    password_hash text NOT NULL,
    role text NOT NULL CHECK (role IN ('admin', 'user')),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- "Mestre" e "mestre" são a mesma conta.
CREATE UNIQUE INDEX users_username_lower_key ON users (lower(username));

-- O server guarda só o SHA-256 do token; apagar o usuário apaga as sessões dele.
CREATE TABLE sessions (
    id uuid PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash bytea NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX sessions_user_id_idx ON sessions (user_id);
