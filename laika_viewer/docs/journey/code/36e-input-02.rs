            Action::AddPolyline | Action::AddArrow => {
                let prepared = if matches!(action, Action::AddPolyline) {
                    let mut line = laika_rs::Polyline::new(vec![laika_rs::Point::new(-0.6, -0.4, 0.0),
                        laika_rs::Point::new(0.0, 0.0, 0.0), laika_rs::Point::new(0.6, -0.4, 0.0)]);
                    line.width = 6.0; line.linecolor = laika_rs::Color::new(0.0, 0.0, 0.0, 0.5);
                    crate::chain::PreparedChain::polyline(std::rc::Rc::new(line))?
                } else {
                    let mut line = laika_rs::Line::new(-0.6, 0.3, 0.0, 0.6, 0.3, 0.0);
                    line.width = 5.0; line.linecolor = laika_rs::Color::new(0.0, 0.0, 0.0, 1.0);
                    line.arrowhead = laika_rs::Arrowhead::BOTH;
                    crate::chain::PreparedChain::line(std::rc::Rc::new(line))?
                };
                self.history.try_edit(&mut self.scene, |scene| scene.insert_path(prepared).map(|_| ()))?;
            }
            Action::AddLine => {