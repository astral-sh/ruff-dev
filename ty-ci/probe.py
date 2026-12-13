p='crates/ty_python_semantic/src/types/constraints/paths.rs'
s=open(p).read().replace('if map.sequents.is_empty() {','''thread_local! { static COUNTS: std::cell::RefCell<[u64;8]> = const {std::cell::RefCell::new([0;8])}; }
            COUNTS.with_borrow_mut(|counts| {
                counts[0]+=1;
                let k=if map.sequents.is_empty() {1} else if let [SequentGroup::Ungrouped(g)] = &*map.sequents && g.len()==1 {
                    match g.iter().next().unwrap() {
                        Sequent::PairImpossibility{..}=>3,
                        Sequent::SingleImplication{..}=>4,
                        Sequent::PairImplication{..}=>5,
                        _=>6
                    }
                } else {2};
                counts[k]+=1;
                if counts[0]%100000==0 { eprintln!("census {counts:?}"); }
            });
            if map.sequents.is_empty() {''')
open(p,'w').write(s)
