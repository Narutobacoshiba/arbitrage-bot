-- Table: token_metadata
CREATE TABLE token_metadata (
    token_metadata_id UUID PRIMARY KEY DEFAULT gen_random_uuid (),
    symbol TEXT UNIQUE NOT NULL,
    image TEXT NOT NULL,
    image_url TEXT NOT NULL
);

CREATE INDEX idx_token_metadata_id ON token_metadata (token_metadata_id);

-- Table: token
CREATE TABLE token (
    token_id UUID PRIMARY KEY DEFAULT gen_random_uuid (),
    symbol TEXT NOT NULL,
    name TEXT NOT NULL,
    network TEXT NOT NULL,
    address TEXT NOT NULL,
    decimals INTEGER NOT NULL,
    CONSTRAINT uq_token_address_network UNIQUE (network, address),
    CONSTRAINT fk_token_metadata FOREIGN KEY (symbol) REFERENCES token_metadata (symbol)
);

CREATE INDEX idx_token_symbol ON token (symbol);

CREATE INDEX idx_token_network_symbol ON token (network, symbol);

-- Table: lp_pair
CREATE TABLE lp_pair (
    lp_pair_id UUID PRIMARY KEY DEFAULT gen_random_uuid (),
    token_a_id UUID NOT NULL,
    token_b_id UUID NOT NULL,
    lp_address TEXT UNIQUE,
    lp_version TEXT NOT NULL,
    network TEXT NOT NULL,
    provider TEXT,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT now(),
    is_archived BOOLEAN DEFAULT FALSE,
    CONSTRAINT fk_token_a FOREIGN KEY (token_a_id) REFERENCES token (token_id),
    CONSTRAINT fk_token_b FOREIGN KEY (token_b_id) REFERENCES token (token_id)
);

CREATE INDEX idx_lp_pair_network_tokenAId_tokenBId ON lp_pair (
    network,
    token_a_id,
    token_b_id
);

-- Table: wallet
CREATE TABLE wallet (
    wallet_id UUID PRIMARY KEY DEFAULT gen_random_uuid (),
    wallet_name TEXT,
    notes TEXT,
    is_archived BOOLEAN DEFAULT FALSE,
    address TEXT UNIQUE NOT NULL,
    encrypted_private_key TEXT NOT NULL,
    vm_type TEXT NOT NULL,
    wallet_type TEXT,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT now(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT now()
);

CREATE INDEX idx_walletId ON wallet (wallet_id);

CREATE INDEX idx_walletType ON wallet (wallet_type);

CREATE OR REPLACE FUNCTION update_wallet_updated_at()
RETURNS TRIGGER AS $$
BEGIN
  NEW.updated_at = NOW();
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_update_wallet_updated_at
BEFORE UPDATE ON wallet
FOR EACH ROW
EXECUTE FUNCTION update_wallet_updated_at();

-- Enum: OrderStatus
CREATE TYPE "OrderStatus" AS ENUM ('active', 'paused', 'cancelled');

-- Table: order
CREATE TABLE "order" (
    order_id UUID PRIMARY KEY DEFAULT gen_random_uuid (),
    network TEXT NOT NULL,
    token_quote_id UUID NOT NULL,
    min_amount_trade TEXT NOT NULL,
    max_amount_in TEXT NOT NULL,
    min_profit TEXT NOT NULL,
    max_path_length INTEGER DEFAULT 3,
    "status" "OrderStatus" NOT NULL DEFAULT 'active',
    created_at TIMESTAMP WITH TIME ZONE DEFAULT now(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT now(),
    CONSTRAINT fk_token_quote FOREIGN KEY (token_quote_id) REFERENCES token (token_id)
);

-- Trigger to auto-update updated_at on "order"
CREATE OR REPLACE FUNCTION update_order_updated_at()
RETURNS TRIGGER AS $$
BEGIN
  NEW.updated_at = NOW();
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_update_order_updated_at
BEFORE UPDATE ON "order"
FOR EACH ROW
EXECUTE FUNCTION update_order_updated_at();

-- Join table: order_main_lp_pair
CREATE TABLE order_main_lp_pair (
    order_id UUID NOT NULL,
    lp_pair_id UUID NOT NULL,
    PRIMARY KEY (order_id, lp_pair_id),
    CONSTRAINT fk_order_main FOREIGN KEY (order_id) REFERENCES "order" (order_id) ON DELETE CASCADE,
    CONSTRAINT fk_lp_main FOREIGN KEY (lp_pair_id) REFERENCES lp_pair (lp_pair_id) ON DELETE CASCADE
);

-- Join table: order_proxy_lp_pair
CREATE TABLE order_proxy_lp_pair (
    order_id UUID NOT NULL,
    lp_pair_id UUID NOT NULL,
    PRIMARY KEY (order_id, lp_pair_id),
    CONSTRAINT fk_order_proxy FOREIGN KEY (order_id) REFERENCES "order" (order_id) ON DELETE CASCADE,
    CONSTRAINT fk_lp_proxy FOREIGN KEY (lp_pair_id) REFERENCES lp_pair (lp_pair_id) ON DELETE CASCADE
);

-- Join table: order_wallet
CREATE TABLE order_wallet (
    order_id UUID NOT NULL,
    wallet_id UUID NOT NULL,
    PRIMARY KEY (order_id, wallet_id),
    CONSTRAINT fk_order_wallet FOREIGN KEY (order_id) REFERENCES "order" (order_id) ON DELETE CASCADE,
    CONSTRAINT fk_wallet FOREIGN KEY (wallet_id) REFERENCES wallet (wallet_id) ON DELETE CASCADE
);