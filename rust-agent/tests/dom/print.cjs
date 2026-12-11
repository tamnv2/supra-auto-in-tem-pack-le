'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const script=fs.readFileSync('wms/print.js','utf8');
assert.ok(script && script.includes('window.__supraTemChanV1'));
assert.match(script, /expectedStatus\s*=\s*'đã lưu trữ hàng sau đóng gói'/);
assert.match(script, /Number\.isSafeInteger/);
assert.match(script, /end <= total/);
assert.match(script, /input\[name="startPackage"\]/);
assert.match(script, /input\[name="endPackage"\]/);
assert.match(script, /PRINT_ROW_NOT_UNIQUE/);
assert.match(script, /mat-row,tr,\[role="row"\]/);
assert.match(script, /mat-grid-list mat-grid-tile/);
assert.match(script, /PRINT_CONFIRM_AMBIGUOUS/);
assert.match(script, /PRINT_COMMAND_SENT/);
assert.doesNotMatch(script, /\b(?:screenX|screenY|clientX|clientY|pageX|pageY)\b/);
assert.doesNotMatch(script, /\b(?:localStorage|sessionStorage|document\.cookie)\b/);
assert.match(script,/dialogReason/);
function fixture({status='Đã lưu trữ hàng sau đóng gói', total='4',
  begin='1', end='4', prints=1, confirmButtons=1, decorative=[],
  omitStatusCaption=false, duplicateStatusTiles=false,sku='2',units='24',orderType='Chẵn',splitType=false,conflictingType=false,modalSo=null,afterPrintError=false,afterPrintDialog=false}={}) {
  const so='SOABC12345';
  let activeTab=false, dialogOpen=false, commandCount=0;
  const css={display:'block',visibility:'visible'};
  class Input {get value(){return this._value;} set value(v){this._value=v;} dispatchEvent(){} }
  const make=(extra={})=>({
    isConnected:true,disabled:false,
    getClientRects:()=>[{}],getAttribute:(k)=>null,
    classList:{contains:(c)=>c==='app-table-action-button'},
    closest:(s)=>s.includes('tr')||s.includes('mat-cell')?{}:null,
    querySelector:()=>null, querySelectorAll:()=>[],innerText:'',
    click:()=>{}, ...extra
  });
  const tab = make({innerText:'THÔNG TIN KIỆN HÀNG',
    getAttribute:key=>key==='aria-selected'?(activeTab?'true':'false'):null,
    classList:{contains:c=>c==='mat-tab-label-active'&&activeTab},
    click:()=>{activeTab=true;}});
  const rows=Array.from({length:prints},()=>make({
    classList:{contains:c=>c==='app-table-action-button'},
    querySelector:()=>({textContent:'print'}),
    click:()=>{dialogOpen=true;}
  }));
  const input1=Object.assign(new Input(),make({value:begin}));
  const input2=Object.assign(new Input(),make({value:end}));
  const confirms=Array.from({length:confirmButtons},()=>make({
    innerText:'In Nhãn', click:()=>{commandCount++;dialogOpen=false;}
  }));
  const dialog=make({
    innerText:'Tùy chọn in nhãn Mã SO: '+(modalSo||so)+' Tổng số thùng: '+total+
      ' Số thùng bắt đầu: Số thùng kết thúc: In Nhãn Thoát',
    querySelectorAll:(q)=>q==='input[name="startPackage"]'?[input1]:
      q==='input[name="endPackage"]'?[input2]:
      q==='button'?confirms:[]
  });
  const errorNotice=make({innerText:'In nhãn thất bại'});const unrelated=make({innerText:'Thông báo WMS'});
  const statusEl=make({tagName:'DIV'});
  const nodes=[
    ...(!omitStatusCaption?[{textContent:'Trạng thái:',parentElement:statusEl}]:[]),
    ...decorative.map(textContent=>({textContent,parentElement:statusEl})),
    {textContent:status,parentElement:statusEl},
    {textContent:'Thông tin kiện hàng',parentElement:statusEl},
    ...(orderType===null?[]:[{textContent:'Loại đơn hàng xuất:',parentElement:statusEl},{textContent:orderType,parentElement:statusEl}]),
    ...(conflictingType?[{textContent:'Loại đơn hàng xuất: Lẻ',parentElement:statusEl}]:[])
  ];
  const document={
    body:{innerText:'Tổng số lượng / Tổng SKU: '+units+' (unit) / '+sku+' (sku)'},
    createTreeWalker:()=>({nextNode:(()=>{let i=-1;return ()=>nodes[++i]||null;})()}),
    querySelectorAll:q=>{
      if(q==='[role="tab"],.mat-tab-label')return [tab];
      if(q==='mat-grid-list mat-grid-tile')
        return [...(duplicateStatusTiles?[status,status]:[status]),...(orderType===null?[]:splitType?['Loại đơn hàng xuất:',orderType]:['Loại đơn hàng xuất: '+orderType])]
          .map(text=>make({innerText:text}));
      if(q==='button.app-table-action-button')return rows;
      if(q==='mat-dialog-container')return dialogOpen?[dialog]:afterPrintDialog&&commandCount>0?[unrelated]:[];
      if(q==='[role="dialog"]')return dialogOpen?[dialog]:[];
      if(q==='mat-snack-bar-container,[role="alert"]')return afterPrintError&&commandCount>0?[errorNotice]:[];
      return [];
    }
  };
  const window={};const context={
    window,document,NodeFilter:{SHOW_TEXT:4},
    getComputedStyle:()=>css,
    location:{protocol:'https:',hostname:'wms-supra.winmart.vn',
      pathname:'/sft3/app/saleorder/details/'+so,search:'?PickType=PickOrder'},
    Number,String,RegExp,Array,HTMLInputElement:Input,Event:class Event{}
  };
  vm.runInNewContext(script,context);
  return {api:window.__supraTemChanV1,so,
    commands:()=>commandCount,tab:()=>activeTab,dialog:()=>dialogOpen};
}

{
  const f=fixture();
  assert.equal(f.api.peek(f.so).statusValid,true);
  assert.equal(f.api.peek(f.so).statusSource,'ORDER_HEADER_TILE');
  assert.equal(f.api.peek(f.so).printCount,1);
  assert.equal(f.api.peek(f.so).skuKnown,true);
  assert.equal(f.api.peek(f.so).skuCount,2);
  // A closed dialog must NOT overwrite the top-level valid SO state.
  assert.equal(f.api.peek(f.so).reason,'OK');
  assert.equal(f.api.peek(f.so).dialogReason,'PRINT_DIALOG_ABSENT');
  assert.equal(f.api.perform('TAB',f.so).ok,true);
  assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,true);
  assert.equal(f.api.peek(f.so).rangeValid,true);
  assert.equal(f.api.peek(f.so).fullRange,true);
  assert.equal(f.api.peek(f.so).finishRaw,'4');
  assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,true);
  assert.equal(f.commands(),1);
  assert.equal(f.dialog(),false);
}
{
  const f=fixture({sku:'1',units:'24',total:'1',begin:'1',end:'1'});
  assert.equal(f.api.peek(f.so).skuCount,1);
  assert.equal(f.api.perform('TAB',f.so).ok,true);
  assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,true);
  assert.equal(f.api.peek(f.so).fullRange,true);
  assert.equal(f.api.peek(f.so).total,1);
}
{
  const f=fixture({total:'4',begin:'2',end:'4'});
  f.api.perform('TAB',f.so);f.api.perform('OPEN_PRINT',f.so);
  assert.equal(f.api.peek(f.so).rangeValid,true);
  assert.equal(f.api.peek(f.so).fullRange,false);
  assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,false);
  assert.equal(f.commands(),0);
}
for(const end of ['1.3','0.6','-1','0','NaN','10000']){
  const f=fixture({end});
  f.api.perform('TAB',f.so);f.api.perform('OPEN_PRINT',f.so);
  assert.equal(f.api.peek(f.so).rangeValid,false,'end='+end);
  assert.equal(f.api.peek(f.so).finishRaw,end==='NaN'?'KHÔNG ĐỌC ĐƯỢC':end);
  assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,false);
  assert.equal(f.commands(),0);
}
for(const total of ['1.5','0','-2']){
  const f=fixture({total});
  f.api.perform('TAB',f.so);f.api.perform('OPEN_PRINT',f.so);
  assert.equal(f.api.peek(f.so).rangeValid,false,'total='+total);
}
{
  // Regression: WMS may render decorative/help text between the field caption
  // and the green status value. Old code used only the first following text.
  const f=fixture({decorative:[' ','?', '•']});
  assert.equal(f.api.peek(f.so).statusValid,true);
  assert.equal(f.api.peek(f.so).statusKnown,true);
}
{
  // Actual field trace: WMS status is in a mat-grid-tile, while its caption
  // can be absent after moving to the "Thông tin kiện hàng" tab.
  const f=fixture({omitStatusCaption:true});
  assert.equal(f.api.peek(f.so).statusValid,true);
  assert.equal(f.api.peek(f.so).statusSource,'ORDER_HEADER_TILE');
  assert.equal(f.api.perform('TAB',f.so).ok,true);
  assert.equal(f.api.peek(f.so).printCount,1);
  assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,true);
  assert.equal(f.dialog(),true);
}
{
  // Multiple same status tiles is ambiguous; never click a print button.
  const f=fixture({omitStatusCaption:true,duplicateStatusTiles:true});
  assert.equal(f.api.peek(f.so).statusValid,false);
  assert.equal(f.api.peek(f.so).statusSource,'HEADER_STATUS_AMBIGUOUS');
  assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,false);
}
{
  const f=fixture({status:'Đang đóng gói'});
  assert.equal(f.api.peek(f.so).statusValid,false);
  assert.equal(f.api.peek(f.so).reason,'STATUS_NOT_READY');
  assert.equal(f.api.perform('TAB',f.so).reason,'STATUS_NOT_READY');
  assert.equal(f.api.perform('OPEN_PRINT',f.so).reason,'STATUS_NOT_READY');
}
{
  const f=fixture({status:'Đã lấy hàng'});
  assert.equal(f.api.peek(f.so).gatherEligible,true);
  assert.equal(f.api.peek(f.so).statusValid,false);
  assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,false);
  assert.equal(f.api.peek('OTHER123').ok,false);
}
for (const status of ['Đã lấy hàng sau đóng gói','Đã kiểm đếm và đóng gói','Đang lấy hàng']) {
  const f=fixture({status});
  assert.notEqual(f.api.peek(f.so).gatherEligible,true);
}
{
  const f=fixture({status:'Đã lấy hàng',duplicateStatusTiles:true});
  assert.notEqual(f.api.peek(f.so).gatherEligible,true);
}
{
  const f=fixture({prints:2});
  f.api.perform('TAB',f.so);
  assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,false);
  assert.equal(f.dialog(),false);
}
{
  const f=fixture({confirmButtons:2});
  f.api.perform('TAB',f.so);f.api.perform('OPEN_PRINT',f.so);
  assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,false);
  assert.equal(f.commands(),0);
}
console.log('Even carton confirmation and dual-operation checks PASS: status, exact SO, integer box range, unique print, one-shot click');


{const f=fixture({sku:'1',units:'24',total:'3',begin:'1',end:'3'});assert.equal(f.api.perform('TAB',f.so).ok,true);assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,true);assert.equal(f.api.peek(f.so).fullRange,true);assert.equal(f.api.peek(f.so).total,3);assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,true);assert.equal(f.commands(),1);}

for(const status of ['Đã lấy hàng','Đã lưu trữ hàng sau đóng gói']){
  for(const orderType of ['Lẻ','Chẵn khác',null]){
    const f=fixture({status,orderType});
    assert.equal(f.api.peek(f.so).orderTypeEven,false);
    assert.equal(f.api.perform('TAB',f.so).ok,false);
    assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,false);
    assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,false);
    assert.equal(f.commands(),0);
  }
}
{const f=fixture({splitType:true});assert.equal(f.api.peek(f.so).orderTypeEven,true);}
{const f=fixture({conflictingType:true});assert.equal(f.api.peek(f.so).orderTypeEven,false);}

for(const total of [1,99,100,101,199,200,201,350,1000]){
  const f=fixture({total:String(total),end:String(total)});
  f.api.perform('TAB',f.so);
  for(let begin=1;begin<=total;begin+=100){
    assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,true);
    const b={begin,finish:Math.min(begin+99,total),total};
    if(total>100 && begin===1)assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,false);
    assert.equal(f.api.perform('SET_BATCH',f.so,b).ok,true);
    const p=f.api.peek(f.so);assert.equal(p.begin,b.begin);assert.equal(p.finish,b.finish);
    assert.equal(f.api.perform('PRINT_LABEL',f.so,{...b,finish:b.finish+1}).ok,false);
    assert.equal(f.api.perform('PRINT_LABEL',f.so,b).ok,true);
    assert.equal(f.api.perform('PRINT_LABEL',f.so,b).ok,false);
  }
  assert.equal(f.commands(),Math.ceil(total/100));
}
{const f=fixture({total:'201',end:'201'});f.api.perform('TAB',f.so);f.api.perform('OPEN_PRINT',f.so);
assert.equal(f.api.perform('SET_BATCH',f.so,{begin:1,finish:101,total:201}).ok,false);
assert.equal(f.api.perform('SET_BATCH',f.so,{begin:101,finish:200,total:202}).ok,false);
assert.equal(f.commands(),0);}

{const f=fixture({modalSo:'SOABC12345EXTRA'});f.api.perform('TAB',f.so);f.api.perform('OPEN_PRINT',f.so);
assert.equal(f.api.peek(f.so).rangeValid,false);assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,false);assert.equal(f.commands(),0);}

for(const option of [{afterPrintError:true},{afterPrintDialog:true}]){
 const f=fixture(option);f.api.perform('TAB',f.so);f.api.perform('OPEN_PRINT',f.so);
 assert.equal(f.api.perform('PRINT_LABEL',f.so).ok,true);
 const p=f.api.peek(f.so);assert.equal(p.printFailure||p.blockingDialog,true);
 assert.equal(f.api.perform('OPEN_PRINT',f.so).ok,false);assert.equal(f.commands(),1);
}
