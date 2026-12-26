pub fn subtotal(unit_price: u32, quantity: u32) -> Option<u32> {
    unit_price.checked_add(quantity)
}

pub fn retry_allowed(attempt: u8, limit: u8) -> bool {
    attempt < limit
}
