pub struct EventQueue<E> {
    read: Vec<E>,
    write: Vec<E>,
}

impl<E> Default for EventQueue<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E> EventQueue<E> {
    pub fn new() -> Self {
        Self { read: Vec::new(), write: Vec::new() }
    }
    pub fn push(&mut self, ev: E) {
        self.write.push(ev);
    }
    pub fn drain_read(&self) -> &[E] {
        &self.read
    }
    pub fn swap(&mut self) {
        self.read.clear();
        std::mem::swap(&mut self.read, &mut self.write);
    }
    pub fn clear(&mut self) {
        self.read.clear();
        self.write.clear();
    }
}
