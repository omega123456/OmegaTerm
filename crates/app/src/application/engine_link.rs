use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::engine::Engine;

pub trait EngineLink {
    fn request(&self, request: Request);
}

impl EngineLink for Engine {
    fn request(&self, request: Request) {
        Self::request(self, request);
    }
}
