// Tacos La Inge - Punto de venta en Solana (Anchor)
use anchor_lang::prelude::*;

// Solana Playground reemplaza este ID al hacer "Build".
declare_id!("G2Q48tpJnbw5pCZCX6mrMfv3EL6aNnj7VFH5y3HqV92r");

#[program]
pub mod tacos_la_inge {
    use super::*;

    /// Dia 1: crea la tienda. Quien firma es el administrador.
    pub fn crear_tienda(ctx: Context<CrearTienda>, nombre: String) -> Result<()> {
        validar_nombre(&nombre)?;
        let tienda = &mut ctx.accounts.tienda;
        tienda.admin = ctx.accounts.admin.key();
        tienda.nombre = nombre;
        tienda.total_productos = 0;
        tienda.total_ventas = 0;
        tienda.cajeros = Vec::new();
        Ok(())
    }

    /// El admin autoriza a un cajero para vender (maximo 5).
    pub fn agregar_cajero(ctx: Context<AdministrarTienda>, cajero: Pubkey) -> Result<()> {
        let tienda = &mut ctx.accounts.tienda;
        require!(!tienda.cajeros.contains(&cajero), ErrorTienda::CajeroRepetido);
        require!(tienda.cajeros.len() < 5, ErrorTienda::DemasiadosCajeros);
        tienda.cajeros.push(cajero);
        Ok(())
    }

    /// Dia 1: registra un producto con precio (lamports) y existencias.
    pub fn registrar_producto(
        ctx: Context<RegistrarProducto>,
        nombre: String,
        precio: u64,
        existencias: u64,
    ) -> Result<()> {
        validar_nombre(&nombre)?;
        require!(precio > 0, ErrorTienda::ValorInvalido);

        let tienda_key = ctx.accounts.tienda.key();
        let id = ctx.accounts.tienda.total_productos;

        let producto = &mut ctx.accounts.producto;
        producto.tienda = tienda_key;
        producto.id = id;
        producto.nombre = nombre;
        producto.precio = precio;
        producto.existencias = existencias;

        ctx.accounts.tienda.total_productos = id.checked_add(1).ok_or(ErrorTienda::Desbordamiento)?;
        Ok(())
    }

    /// Dia 3: registra una venta, calcula el importe y descuenta inventario.
    pub fn registrar_venta(ctx: Context<RegistrarVenta>, cantidad: u64) -> Result<()> {
        let vendedor = ctx.accounts.vendedor.key();
        let tienda = &ctx.accounts.tienda;
        require!(
            vendedor == tienda.admin || tienda.cajeros.contains(&vendedor),
            ErrorTienda::NoAutorizado
        );
        require!(cantidad > 0, ErrorTienda::ValorInvalido);

        let tienda_key = tienda.key();
        let folio = tienda.total_ventas;

        let producto = &mut ctx.accounts.producto;
        let restantes = producto
            .existencias
            .checked_sub(cantidad)
            .ok_or(ErrorTienda::ExistenciasInsuficientes)?;
        let total = producto
            .precio
            .checked_mul(cantidad)
            .ok_or(ErrorTienda::Desbordamiento)?;
        producto.existencias = restantes;
        let producto_key = producto.key();

        let venta = &mut ctx.accounts.venta;
        venta.tienda = tienda_key;
        venta.producto = producto_key;
        venta.vendedor = vendedor;
        venta.folio = folio;
        venta.cantidad = cantidad;
        venta.total = total;
        venta.fecha = Clock::get()?.unix_timestamp;

        ctx.accounts.tienda.total_ventas = folio.checked_add(1).ok_or(ErrorTienda::Desbordamiento)?;
        Ok(())
    }

    /// Dia 5: el admin reabastece un producto.
    pub fn reabastecer(ctx: Context<Reabastecer>, cantidad: u64) -> Result<()> {
        require!(cantidad > 0, ErrorTienda::ValorInvalido);
        let producto = &mut ctx.accounts.producto;
        producto.existencias = producto
            .existencias
            .checked_add(cantidad)
            .ok_or(ErrorTienda::Desbordamiento)?;
        Ok(())
    }
}

fn validar_nombre(nombre: &str) -> Result<()> {
    require!(!nombre.is_empty() && nombre.len() <= 32, ErrorTienda::ValorInvalido);
    Ok(())
}

#[derive(Accounts)]
pub struct CrearTienda<'info> {
    #[account(
        init,
        payer = admin,
        space = 8 + Tienda::INIT_SPACE,
        seeds = [b"tienda", admin.key().as_ref()],
        bump
    )]
    pub tienda: Account<'info, Tienda>,
    #[account(mut)]
    pub admin: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct AdministrarTienda<'info> {
    #[account(mut, has_one = admin @ ErrorTienda::NoAutorizado)]
    pub tienda: Account<'info, Tienda>,
    pub admin: Signer<'info>,
}

#[derive(Accounts)]
pub struct RegistrarProducto<'info> {
    #[account(mut, has_one = admin @ ErrorTienda::NoAutorizado)]
    pub tienda: Account<'info, Tienda>,
    #[account(
        init,
        payer = admin,
        space = 8 + Producto::INIT_SPACE,
        seeds = [b"producto", tienda.key().as_ref(), &tienda.total_productos.to_le_bytes()],
        bump
    )]
    pub producto: Account<'info, Producto>,
    #[account(mut)]
    pub admin: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RegistrarVenta<'info> {
    #[account(mut)]
    pub tienda: Account<'info, Tienda>,
    #[account(mut, has_one = tienda)]
    pub producto: Account<'info, Producto>,
    #[account(
        init,
        payer = vendedor,
        space = 8 + Venta::INIT_SPACE,
        seeds = [b"venta", tienda.key().as_ref(), &tienda.total_ventas.to_le_bytes()],
        bump
    )]
    pub venta: Account<'info, Venta>,
    #[account(mut)]
    pub vendedor: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Reabastecer<'info> {
    #[account(has_one = admin @ ErrorTienda::NoAutorizado)]
    pub tienda: Account<'info, Tienda>,
    #[account(mut, has_one = tienda)]
    pub producto: Account<'info, Producto>,
    pub admin: Signer<'info>,
}

#[account]
#[derive(InitSpace)]
pub struct Tienda {
    pub admin: Pubkey,
    #[max_len(32)]
    pub nombre: String,
    pub total_productos: u64,
    pub total_ventas: u64,
    #[max_len(5)]
    pub cajeros: Vec<Pubkey>,
}

#[account]
#[derive(InitSpace)]
pub struct Producto {
    pub tienda: Pubkey,
    pub id: u64,
    #[max_len(32)]
    pub nombre: String,
    pub precio: u64,
    pub existencias: u64,
}

#[account]
#[derive(InitSpace)]
pub struct Venta {
    pub tienda: Pubkey,
    pub producto: Pubkey,
    pub vendedor: Pubkey,
    pub folio: u64,
    pub cantidad: u64,
    pub total: u64,
    pub fecha: i64,
}

#[error_code]
pub enum ErrorTienda {
    #[msg("No tienes permiso para esta operacion")]
    NoAutorizado,
    #[msg("Existencias insuficientes")]
    ExistenciasInsuficientes,
    #[msg("Valor invalido")]
    ValorInvalido,
    #[msg("El cajero ya esta registrado")]
    CajeroRepetido,
    #[msg("Maximo 5 cajeros")]
    DemasiadosCajeros,
    #[msg("Desbordamiento numerico")]
    Desbordamiento,
}
