            Action::AddPoint => {
                let mut point = laika_rs::Point::new(0.0, 0.0, 0.0);
                point.width = 12.0; point.pointcolor = laika_rs::Color::new(0.0, 0.0, 0.0, 0.5);
                let prepared = crate::marker::PreparedPoint::new(std::rc::Rc::new(point))?;
                self.history.try_edit(&mut self.scene, |scene| scene.insert_point(prepared).map(|_| ()))?;
            }
            Action::AddLine => {