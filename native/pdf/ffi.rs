//! Minimal public C ABI for the pinned PDFium 7999 build. The renderer thread
//! constructs one instance. Every document keeps it alive via Rc, never Send.
#![allow(non_snake_case)]
use anyhow::{Context, Result};
use libloading::Library;
use std::{
    ffi::{c_char, c_ulong, c_void},
    path::Path,
    rc::Rc,
};

pub type Ptr = *mut c_void;
pub type ULong = c_ulong;
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Matrix {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}
#[repr(C)]
pub struct WriteCallback {
    pub version: i32,
    pub write: unsafe extern "C" fn(*mut WriteCallback, *const u8, ULong) -> i32,
}
#[repr(C)]
pub struct ReadCallback {
    pub len: ULong,
    pub read: unsafe extern "C" fn(Ptr, ULong, *mut u8, ULong) -> i32,
    pub data: Ptr,
}
// The version 1 form callback table contains optional pointers. No JavaScript,
// navigation, submission, editing, or document-supplied actions are enabled.
#[repr(C)]
pub struct FormCallbacks {
    pub version: i32,
    pub nulls: [usize; 64],
}
macro_rules! bindings{
 ($($name:ident($($param:ty),*) $(-> $ret:ty)?;)+)=>{
   pub struct Api{$(pub $name:unsafe extern "system" fn($($param),*) $(-> $ret)?,)+_module:Library}
   impl Api{
    pub fn open(file:&Path)->Result<Rc<Self>>{
     // SAFETY: only the application-bundled library is loaded. Symbol types
     // match public/fpdf*.h for the version pinned by prepare_pdfium.py.
     unsafe {
      let lib=Library::new(file).with_context(||format!("无法加载 PDF 组件 {}",file.display()))?;
      let api=Self{$($name:*lib.get(concat!(stringify!($name),"\0").as_bytes())?,)+_module:lib};
      (api.FPDF_InitLibrary)();
      Ok(Rc::new(api))
     }
    }
   }
 }
}
bindings! {
 FPDF_InitLibrary();
 FPDF_DestroyLibrary();
 FPDF_LoadMemDocument64(*const u8,usize,*const c_char)->Ptr;
 FPDF_CreateNewDocument()->Ptr;
 FPDF_CloseDocument(Ptr);
 FPDF_GetLastError()->ULong;
 FPDF_GetSecurityHandlerRevision(Ptr)->i32;
 FPDF_GetPageCount(Ptr)->i32;
 FPDF_GetSignatureCount(Ptr)->i32;
 FPDF_GetFormType(Ptr)->i32;
 FPDFDOC_InitFormFillEnvironment(Ptr,*mut FormCallbacks)->Ptr;
 FPDFDOC_ExitFormFillEnvironment(Ptr);
 FORM_OnAfterLoadPage(Ptr,Ptr);
 FORM_OnBeforeClosePage(Ptr,Ptr);
 FPDF_FFLDraw(Ptr,Ptr,Ptr,i32,i32,i32,i32,i32,i32);
 FPDF_LoadPage(Ptr,i32)->Ptr;
 FPDF_ClosePage(Ptr);
 FPDFPage_GetRotation(Ptr)->i32;
 FPDFPage_SetRotation(Ptr,i32);
 FPDFPage_GetMediaBox(Ptr,*mut f32,*mut f32,*mut f32,*mut f32)->i32;
 FPDFPage_GetCropBox(Ptr,*mut f32,*mut f32,*mut f32,*mut f32)->i32;
 FPDF_GetPageWidthF(Ptr)->f32;
 FPDF_GetPageHeightF(Ptr)->f32;
 FPDFBitmap_CreateEx(i32,i32,i32,Ptr,i32)->Ptr;
 FPDFBitmap_Destroy(Ptr);
 FPDF_RenderPageBitmap(Ptr,Ptr,i32,i32,i32,i32,i32,i32);
 FPDFPage_CountObjects(Ptr)->i32;
 FPDFPage_GetObject(Ptr,i32)->Ptr;
 FPDFPageObj_GetType(Ptr)->i32;
 FPDFPageObj_GetMatrix(Ptr,*mut Matrix)->i32;
 FPDFPageObj_GetFillColor(Ptr,*mut u32,*mut u32,*mut u32,*mut u32)->i32;
 FPDFPageObj_GetBounds(Ptr,*mut f32,*mut f32,*mut f32,*mut f32)->i32;
 FPDFText_LoadPage(Ptr)->Ptr;
 FPDFText_ClosePage(Ptr);
 FPDFText_CountChars(Ptr)->i32;
 FPDFText_GetUnicode(Ptr,i32)->u32;
 FPDFText_GetCharBox(Ptr,i32,*mut f64,*mut f64,*mut f64,*mut f64)->i32;
 FPDFText_GetCharAngle(Ptr,i32)->f32;
 FPDFText_GetFontSize(Ptr,i32)->f64;
 FPDFTextObj_GetFontSize(Ptr,*mut f32)->i32;
 FPDFTextObj_GetText(Ptr,Ptr,*mut u16,ULong)->ULong;
 FPDFTextObj_GetFont(Ptr)->Ptr;
 FPDFTextObj_GetTextRenderMode(Ptr)->i32;
 FPDFFont_GetWeight(Ptr)->i32;
 FPDFPage_New(Ptr,i32,f64,f64)->Ptr;
 FPDF_ImportPagesByIndex(Ptr,Ptr,*const i32,ULong,i32)->i32;
 FPDFPage_RemoveObject(Ptr,Ptr)->i32;
 FPDFPageObj_Destroy(Ptr);
 FPDFPage_GenerateContent(Ptr)->i32;
 FPDF_SaveAsCopy(Ptr,*mut WriteCallback,ULong)->i32;
 FPDFText_LoadCidType2Font(Ptr,*const u8,u32,*const c_char,*const u8,u32)->Ptr;
 FPDFFont_Close(Ptr);
 FPDFPageObj_CreateTextObj(Ptr,Ptr,f32)->Ptr;
 FPDFText_SetCharcodes(Ptr,*const u32,usize)->i32;
 FPDFTextObj_SetTextRenderMode(Ptr,i32)->i32;
 FPDFPageObj_CreateNewPath(f32,f32)->Ptr;
 FPDFPath_MoveTo(Ptr,f32,f32)->i32;
 FPDFPath_LineTo(Ptr,f32,f32)->i32;
 FPDFPath_Close(Ptr)->i32;
 FPDFPath_SetDrawMode(Ptr,i32,i32)->i32;
 FPDFPageObj_NewImageObj(Ptr)->Ptr;
 FPDFImageObj_SetBitmap(*mut Ptr,i32,Ptr,Ptr)->i32;
 FPDFImageObj_LoadJpegFileInline(*mut Ptr,i32,Ptr,*mut ReadCallback)->i32;
 FPDFPageObj_SetMatrix(Ptr,*const Matrix)->i32;
 FPDFPageObj_SetFillColor(Ptr,u32,u32,u32,u32)->i32;
 FPDFPageObj_SetStrokeColor(Ptr,u32,u32,u32,u32)->i32;
 FPDFPageObj_SetStrokeWidth(Ptr,f32)->i32;
 FPDFPageObj_SetBlendMode(Ptr,*const c_char);
 FPDFPageObj_SetLineJoin(Ptr,i32)->i32;
 FPDFPageObj_SetLineCap(Ptr,i32)->i32;
 FPDFPage_InsertObject(Ptr,Ptr)->i32;
}
impl Drop for Api {
    fn drop(&mut self) {
        unsafe { (self.FPDF_DestroyLibrary)() }
    }
}
