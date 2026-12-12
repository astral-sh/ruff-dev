from pathlib import Path
source="""fn actual(mut files: Vec<usize>, workers: usize, db: &[Option<String>]) -> Vec<usize> {
if workers==1 { return files }
"""
raw=Path('async.patch').read_text().splitlines()
impl='\n'.join(l[1:]for l in raw if l.startswith('+') and not l.startswith('+++'))
source+=impl.replace('rayon::current_num_threads()','workers').replace('ruff_db::source::is_notebook(db, files[i])','db[files[i]].is_none()').replace('ruff_db::source::source_text(db, files[i])','db[files[i]].as_ref().unwrap()')
source+="""
files
}
fn verify(src:&[Option<String>],workers:usize){
 let w=workers.min(8);
 let seq:Vec<_>=(0..src.len()).collect();
 let a=actual(seq.clone(),workers,src);
 let mut b=seq.clone();
 if w>1 && seq.len()>w {
    let counts:Vec<_>=src.iter().enumerate().map(|(i,s)|{
        if i==0 || i>=4*w {return 0}
        s.as_ref().map_or(0,|s|s.as_bytes()[..32768.min(s.len())].windows(6).filter(|a|*a==b"await ").count())
    }).collect();
    b[1..].sort_by_key(|&i| {
      let better=counts.iter().enumerate().filter(|&(j,&k)|k>counts[i]||(k==counts[i]&&j<i)).count();
      counts[i]==0 || better>=w-1
    });
 }
 assert_eq!(a,b);
}
fn main(){
 let mut total=0;
 for len in 0..9 {
   for bits in 0..4u32.pow(len) {
     let src=(0..len).map(|i|match (bits>>(2*i))&3 {
         0=>None, n=>Some("await ".repeat(n as usize-1)),
     }).collect::<Vec<_>>();
     for w in 1..=9 {verify(&src,w);total+=1;}
   }
 }
 for border in 32761..32771 {
    let mut src:Vec<_>=(0..40).map(|i|Some("await ".repeat(i%4))).collect();
    src[5]=Some(" ".repeat(border)+"await 🦀");
    src[6]=Some(" ".repeat(border)+"🦀await ");
    src[32]=Some("await ".repeat(400));
    for w in 1..=32 {verify(&src,w);total+=1;}
 }
 println!("{total} permutation checks passed");
}
"""
Path('review.rs').write_text(source)
