import{g as oe,s as ce,t as le,q as de,a as ue,b as fe,_ as c,c as Z,d as he,l as G,k as ke,z as me,u as ye}from"./mermaid.core-Cj6-J-Yx.js";import{s as mt,a as M,d as ge}from"./Middleware-djNgEs_o.js";import{a as ve,b as pe,d as Te,c as xe,e as be,f as we}from"./duration-nEjyCNbm.js";import{t as _e,m as Ce,a as De,l as Ee,h as Se,b as Yt,c as Bt,d as Ie,e as Ae,f as Fe,g as Le,i as Me,j as Oe,k as Ve,n as zt,o as qt,p as jt,s as Ut,q as Gt}from"./d3-scale-DkW0ploF.js";import"./index-If8cTn73.js";import"./channel-CRF4cdXB.js";var _t=(function(){var t=c(function(y,n,u,f){for(u=u||{},f=y.length;f--;u[y[f]]=n);return u},"o"),e=[6,8,10,12,13,14,15,16,17,18,20,21,22,23,24,25,26,27,28,29,30,31,33,35,36,38,40],i=[1,26],a=[1,27],r=[1,28],h=[1,29],m=[1,30],C=[1,31],O=[1,32],q=[1,33],I=[1,34],V=[1,9],F=[1,10],B=[1,11],P=[1,12],R=[1,13],_=[1,14],it=[1,15],at=[1,16],rt=[1,19],nt=[1,20],K=[1,21],ot=[1,22],ct=[1,23],lt=[1,25],dt=[1,35],k={trace:c(function(){},"trace"),yy:{},symbols_:{error:2,start:3,gantt:4,document:5,EOF:6,line:7,SPACE:8,statement:9,NL:10,weekday:11,weekday_monday:12,weekday_tuesday:13,weekday_wednesday:14,weekday_thursday:15,weekday_friday:16,weekday_saturday:17,weekday_sunday:18,weekend:19,weekend_friday:20,weekend_saturday:21,dateFormat:22,inclusiveEndDates:23,topAxis:24,axisFormat:25,tickInterval:26,excludes:27,includes:28,todayMarker:29,title:30,acc_title:31,acc_title_value:32,acc_descr:33,acc_descr_value:34,acc_descr_multiline_value:35,section:36,clickStatement:37,taskTxt:38,taskData:39,click:40,callbackname:41,callbackargs:42,href:43,clickStatementDebug:44,$accept:0,$end:1},terminals_:{2:"error",4:"gantt",6:"EOF",8:"SPACE",10:"NL",12:"weekday_monday",13:"weekday_tuesday",14:"weekday_wednesday",15:"weekday_thursday",16:"weekday_friday",17:"weekday_saturday",18:"weekday_sunday",20:"weekend_friday",21:"weekend_saturday",22:"dateFormat",23:"inclusiveEndDates",24:"topAxis",25:"axisFormat",26:"tickInterval",27:"excludes",28:"includes",29:"todayMarker",30:"title",31:"acc_title",32:"acc_title_value",33:"acc_descr",34:"acc_descr_value",35:"acc_descr_multiline_value",36:"section",38:"taskTxt",39:"taskData",40:"click",41:"callbackname",42:"callbackargs",43:"href"},productions_:[0,[3,3],[5,0],[5,2],[7,2],[7,1],[7,1],[7,1],[11,1],[11,1],[11,1],[11,1],[11,1],[11,1],[11,1],[19,1],[19,1],[9,1],[9,1],[9,1],[9,1],[9,1],[9,1],[9,1],[9,1],[9,1],[9,1],[9,1],[9,2],[9,2],[9,1],[9,1],[9,1],[9,2],[37,2],[37,3],[37,3],[37,4],[37,3],[37,4],[37,2],[44,2],[44,3],[44,3],[44,4],[44,3],[44,4],[44,2]],performAction:c(function(n,u,f,d,b,s,x){var l=s.length-1;switch(b){case 1:return s[l-1];case 2:this.$=[];break;case 3:s[l-1].push(s[l]),this.$=s[l-1];break;case 4:case 5:this.$=s[l];break;case 6:case 7:this.$=[];break;case 8:d.setWeekday("monday");break;case 9:d.setWeekday("tuesday");break;case 10:d.setWeekday("wednesday");break;case 11:d.setWeekday("thursday");break;case 12:d.setWeekday("friday");break;case 13:d.setWeekday("saturday");break;case 14:d.setWeekday("sunday");break;case 15:d.setWeekend("friday");break;case 16:d.setWeekend("saturday");break;case 17:d.setDateFormat(s[l].substr(11)),this.$=s[l].substr(11);break;case 18:d.enableInclusiveEndDates(),this.$=s[l].substr(18);break;case 19:d.TopAxis(),this.$=s[l].substr(8);break;case 20:d.setAxisFormat(s[l].substr(11)),this.$=s[l].substr(11);break;case 21:d.setTickInterval(s[l].substr(13)),this.$=s[l].substr(13);break;case 22:d.setExcludes(s[l].substr(9)),this.$=s[l].substr(9);break;case 23:d.setIncludes(s[l].substr(9)),this.$=s[l].substr(9);break;case 24:d.setTodayMarker(s[l].substr(12)),this.$=s[l].substr(12);break;case 27:d.setDiagramTitle(s[l].substr(6)),this.$=s[l].substr(6);break;case 28:this.$=s[l].trim(),d.setAccTitle(this.$);break;case 29:case 30:this.$=s[l].trim(),d.setAccDescription(this.$);break;case 31:d.addSection(s[l].substr(8)),this.$=s[l].substr(8);break;case 33:d.addTask(s[l-1],s[l]),this.$="task";break;case 34:this.$=s[l-1],d.setClickEvent(s[l-1],s[l],null);break;case 35:this.$=s[l-2],d.setClickEvent(s[l-2],s[l-1],s[l]);break;case 36:this.$=s[l-2],d.setClickEvent(s[l-2],s[l-1],null),d.setLink(s[l-2],s[l]);break;case 37:this.$=s[l-3],d.setClickEvent(s[l-3],s[l-2],s[l-1]),d.setLink(s[l-3],s[l]);break;case 38:this.$=s[l-2],d.setClickEvent(s[l-2],s[l],null),d.setLink(s[l-2],s[l-1]);break;case 39:this.$=s[l-3],d.setClickEvent(s[l-3],s[l-1],s[l]),d.setLink(s[l-3],s[l-2]);break;case 40:this.$=s[l-1],d.setLink(s[l-1],s[l]);break;case 41:case 47:this.$=s[l-1]+" "+s[l];break;case 42:case 43:case 45:this.$=s[l-2]+" "+s[l-1]+" "+s[l];break;case 44:case 46:this.$=s[l-3]+" "+s[l-2]+" "+s[l-1]+" "+s[l];break}},"anonymous"),table:[{3:1,4:[1,2]},{1:[3]},t(e,[2,2],{5:3}),{6:[1,4],7:5,8:[1,6],9:7,10:[1,8],11:17,12:i,13:a,14:r,15:h,16:m,17:C,18:O,19:18,20:q,21:I,22:V,23:F,24:B,25:P,26:R,27:_,28:it,29:at,30:rt,31:nt,33:K,35:ot,36:ct,37:24,38:lt,40:dt},t(e,[2,7],{1:[2,1]}),t(e,[2,3]),{9:36,11:17,12:i,13:a,14:r,15:h,16:m,17:C,18:O,19:18,20:q,21:I,22:V,23:F,24:B,25:P,26:R,27:_,28:it,29:at,30:rt,31:nt,33:K,35:ot,36:ct,37:24,38:lt,40:dt},t(e,[2,5]),t(e,[2,6]),t(e,[2,17]),t(e,[2,18]),t(e,[2,19]),t(e,[2,20]),t(e,[2,21]),t(e,[2,22]),t(e,[2,23]),t(e,[2,24]),t(e,[2,25]),t(e,[2,26]),t(e,[2,27]),{32:[1,37]},{34:[1,38]},t(e,[2,30]),t(e,[2,31]),t(e,[2,32]),{39:[1,39]},t(e,[2,8]),t(e,[2,9]),t(e,[2,10]),t(e,[2,11]),t(e,[2,12]),t(e,[2,13]),t(e,[2,14]),t(e,[2,15]),t(e,[2,16]),{41:[1,40],43:[1,41]},t(e,[2,4]),t(e,[2,28]),t(e,[2,29]),t(e,[2,33]),t(e,[2,34],{42:[1,42],43:[1,43]}),t(e,[2,40],{41:[1,44]}),t(e,[2,35],{43:[1,45]}),t(e,[2,36]),t(e,[2,38],{42:[1,46]}),t(e,[2,37]),t(e,[2,39])],defaultActions:{},parseError:c(function(n,u){if(u.recoverable)this.trace(n);else{var f=new Error(n);throw f.hash=u,f}},"parseError"),parse:c(function(n){var u=this,f=[0],d=[],b=[null],s=[],x=this.table,l="",L=0,o=0,g=2,v=1,D=s.slice.call(arguments,1),p=Object.create(this.lexer),S={yy:{}};for(var E in this.yy)Object.prototype.hasOwnProperty.call(this.yy,E)&&(S.yy[E]=this.yy[E]);p.setInput(n,S.yy),S.yy.lexer=p,S.yy.parser=this,typeof p.yylloc>"u"&&(p.yylloc={});var ut=p.yylloc;s.push(ut);var Tt=p.options&&p.options.ranges;typeof S.yy.parseError=="function"?this.parseError=S.yy.parseError:this.parseError=Object.getPrototypeOf(this).parseError;function ne(N){f.length=f.length-2*N,b.length=b.length-N,s.length=s.length-N}c(ne,"popStack");function Pt(){var N;return N=d.pop()||p.lex()||v,typeof N!="number"&&(N instanceof Array&&(d=N,N=d.pop()),N=u.symbols_[N]||N),N}c(Pt,"lex");for(var W,X,Y,xt,J={},ht,j,Nt,kt;;){if(X=f[f.length-1],this.defaultActions[X]?Y=this.defaultActions[X]:((W===null||typeof W>"u")&&(W=Pt()),Y=x[X]&&x[X][W]),typeof Y>"u"||!Y.length||!Y[0]){var bt="";kt=[];for(ht in x[X])this.terminals_[ht]&&ht>g&&kt.push("'"+this.terminals_[ht]+"'");p.showPosition?bt="Parse error on line "+(L+1)+`:
`+p.showPosition()+`
Expecting `+kt.join(", ")+", got '"+(this.terminals_[W]||W)+"'":bt="Parse error on line "+(L+1)+": Unexpected "+(W==v?"end of input":"'"+(this.terminals_[W]||W)+"'"),this.parseError(bt,{text:p.match,token:this.terminals_[W]||W,line:p.yylineno,loc:ut,expected:kt})}if(Y[0]instanceof Array&&Y.length>1)throw new Error("Parse Error: multiple actions possible at state: "+X+", token: "+W);switch(Y[0]){case 1:f.push(W),b.push(p.yytext),s.push(p.yylloc),f.push(Y[1]),W=null,o=p.yyleng,l=p.yytext,L=p.yylineno,ut=p.yylloc;break;case 2:if(j=this.productions_[Y[1]][1],J.$=b[b.length-j],J._$={first_line:s[s.length-(j||1)].first_line,last_line:s[s.length-1].last_line,first_column:s[s.length-(j||1)].first_column,last_column:s[s.length-1].last_column},Tt&&(J._$.range=[s[s.length-(j||1)].range[0],s[s.length-1].range[1]]),xt=this.performAction.apply(J,[l,o,L,S.yy,Y[1],b,s].concat(D)),typeof xt<"u")return xt;j&&(f=f.slice(0,-1*j*2),b=b.slice(0,-1*j),s=s.slice(0,-1*j)),f.push(this.productions_[Y[1]][0]),b.push(J.$),s.push(J._$),Nt=x[f[f.length-2]][f[f.length-1]],f.push(Nt);break;case 3:return!0}}return!0},"parse")},w=(function(){var y={EOF:1,parseError:c(function(u,f){if(this.yy.parser)this.yy.parser.parseError(u,f);else throw new Error(u)},"parseError"),setInput:c(function(n,u){return this.yy=u||this.yy||{},this._input=n,this._more=this._backtrack=this.done=!1,this.yylineno=this.yyleng=0,this.yytext=this.matched=this.match="",this.conditionStack=["INITIAL"],this.yylloc={first_line:1,first_column:0,last_line:1,last_column:0},this.options.ranges&&(this.yylloc.range=[0,0]),this.offset=0,this},"setInput"),input:c(function(){var n=this._input[0];this.yytext+=n,this.yyleng++,this.offset++,this.match+=n,this.matched+=n;var u=n.match(/(?:\r\n?|\n).*/g);return u?(this.yylineno++,this.yylloc.last_line++):this.yylloc.last_column++,this.options.ranges&&this.yylloc.range[1]++,this._input=this._input.slice(1),n},"input"),unput:c(function(n){var u=n.length,f=n.split(/(?:\r\n?|\n)/g);this._input=n+this._input,this.yytext=this.yytext.substr(0,this.yytext.length-u),this.offset-=u;var d=this.match.split(/(?:\r\n?|\n)/g);this.match=this.match.substr(0,this.match.length-1),this.matched=this.matched.substr(0,this.matched.length-1),f.length-1&&(this.yylineno-=f.length-1);var b=this.yylloc.range;return this.yylloc={first_line:this.yylloc.first_line,last_line:this.yylineno+1,first_column:this.yylloc.first_column,last_column:f?(f.length===d.length?this.yylloc.first_column:0)+d[d.length-f.length].length-f[0].length:this.yylloc.first_column-u},this.options.ranges&&(this.yylloc.range=[b[0],b[0]+this.yyleng-u]),this.yyleng=this.yytext.length,this},"unput"),more:c(function(){return this._more=!0,this},"more"),reject:c(function(){if(this.options.backtrack_lexer)this._backtrack=!0;else return this.parseError("Lexical error on line "+(this.yylineno+1)+`. You can only invoke reject() in the lexer when the lexer is of the backtracking persuasion (options.backtrack_lexer = true).
`+this.showPosition(),{text:"",token:null,line:this.yylineno});return this},"reject"),less:c(function(n){this.unput(this.match.slice(n))},"less"),pastInput:c(function(){var n=this.matched.substr(0,this.matched.length-this.match.length);return(n.length>20?"...":"")+n.substr(-20).replace(/\n/g,"")},"pastInput"),upcomingInput:c(function(){var n=this.match;return n.length<20&&(n+=this._input.substr(0,20-n.length)),(n.substr(0,20)+(n.length>20?"...":"")).replace(/\n/g,"")},"upcomingInput"),showPosition:c(function(){var n=this.pastInput(),u=new Array(n.length+1).join("-");return n+this.upcomingInput()+`
`+u+"^"},"showPosition"),test_match:c(function(n,u){var f,d,b;if(this.options.backtrack_lexer&&(b={yylineno:this.yylineno,yylloc:{first_line:this.yylloc.first_line,last_line:this.last_line,first_column:this.yylloc.first_column,last_column:this.yylloc.last_column},yytext:this.yytext,match:this.match,matches:this.matches,matched:this.matched,yyleng:this.yyleng,offset:this.offset,_more:this._more,_input:this._input,yy:this.yy,conditionStack:this.conditionStack.slice(0),done:this.done},this.options.ranges&&(b.yylloc.range=this.yylloc.range.slice(0))),d=n[0].match(/(?:\r\n?|\n).*/g),d&&(this.yylineno+=d.length),this.yylloc={first_line:this.yylloc.last_line,last_line:this.yylineno+1,first_column:this.yylloc.last_column,last_column:d?d[d.length-1].length-d[d.length-1].match(/\r?\n?/)[0].length:this.yylloc.last_column+n[0].length},this.yytext+=n[0],this.match+=n[0],this.matches=n,this.yyleng=this.yytext.length,this.options.ranges&&(this.yylloc.range=[this.offset,this.offset+=this.yyleng]),this._more=!1,this._backtrack=!1,this._input=this._input.slice(n[0].length),this.matched+=n[0],f=this.performAction.call(this,this.yy,this,u,this.conditionStack[this.conditionStack.length-1]),this.done&&this._input&&(this.done=!1),f)return f;if(this._backtrack){for(var s in b)this[s]=b[s];return!1}return!1},"test_match"),next:c(function(){if(this.done)return this.EOF;this._input||(this.done=!0);var n,u,f,d;this._more||(this.yytext="",this.match="");for(var b=this._currentRules(),s=0;s<b.length;s++)if(f=this._input.match(this.rules[b[s]]),f&&(!u||f[0].length>u[0].length)){if(u=f,d=s,this.options.backtrack_lexer){if(n=this.test_match(f,b[s]),n!==!1)return n;if(this._backtrack){u=!1;continue}else return!1}else if(!this.options.flex)break}return u?(n=this.test_match(u,b[d]),n!==!1?n:!1):this._input===""?this.EOF:this.parseError("Lexical error on line "+(this.yylineno+1)+`. Unrecognized text.
`+this.showPosition(),{text:"",token:null,line:this.yylineno})},"next"),lex:c(function(){var u=this.next();return u||this.lex()},"lex"),begin:c(function(u){this.conditionStack.push(u)},"begin"),popState:c(function(){var u=this.conditionStack.length-1;return u>0?this.conditionStack.pop():this.conditionStack[0]},"popState"),_currentRules:c(function(){return this.conditionStack.length&&this.conditionStack[this.conditionStack.length-1]?this.conditions[this.conditionStack[this.conditionStack.length-1]].rules:this.conditions.INITIAL.rules},"_currentRules"),topState:c(function(u){return u=this.conditionStack.length-1-Math.abs(u||0),u>=0?this.conditionStack[u]:"INITIAL"},"topState"),pushState:c(function(u){this.begin(u)},"pushState"),stateStackSize:c(function(){return this.conditionStack.length},"stateStackSize"),options:{"case-insensitive":!0},performAction:c(function(u,f,d,b){switch(d){case 0:return this.begin("open_directive"),"open_directive";case 1:return this.begin("acc_title"),31;case 2:return this.popState(),"acc_title_value";case 3:return this.begin("acc_descr"),33;case 4:return this.popState(),"acc_descr_value";case 5:this.begin("acc_descr_multiline");break;case 6:this.popState();break;case 7:return"acc_descr_multiline_value";case 8:break;case 9:break;case 10:break;case 11:return 10;case 12:break;case 13:break;case 14:this.begin("href");break;case 15:this.popState();break;case 16:return 43;case 17:this.begin("callbackname");break;case 18:this.popState();break;case 19:this.popState(),this.begin("callbackargs");break;case 20:return 41;case 21:this.popState();break;case 22:return 42;case 23:this.begin("click");break;case 24:this.popState();break;case 25:return 40;case 26:return 4;case 27:return 22;case 28:return 23;case 29:return 24;case 30:return 25;case 31:return 26;case 32:return 28;case 33:return 27;case 34:return 29;case 35:return 12;case 36:return 13;case 37:return 14;case 38:return 15;case 39:return 16;case 40:return 17;case 41:return 18;case 42:return 20;case 43:return 21;case 44:return"date";case 45:return 30;case 46:return"accDescription";case 47:return 36;case 48:return 38;case 49:return 39;case 50:return":";case 51:return 6;case 52:return"INVALID"}},"anonymous"),rules:[/^(?:%%\{)/i,/^(?:accTitle\s*:\s*)/i,/^(?:(?!\n||)*[^\n]*)/i,/^(?:accDescr\s*:\s*)/i,/^(?:(?!\n||)*[^\n]*)/i,/^(?:accDescr\s*\{\s*)/i,/^(?:[\}])/i,/^(?:[^\}]*)/i,/^(?:%%(?!\{)*[^\n]*)/i,/^(?:[^\}]%%*[^\n]*)/i,/^(?:%%*[^\n]*[\n]*)/i,/^(?:[\n]+)/i,/^(?:\s+)/i,/^(?:%[^\n]*)/i,/^(?:href[\s]+["])/i,/^(?:["])/i,/^(?:[^"]*)/i,/^(?:call[\s]+)/i,/^(?:\([\s]*\))/i,/^(?:\()/i,/^(?:[^(]*)/i,/^(?:\))/i,/^(?:[^)]*)/i,/^(?:click[\s]+)/i,/^(?:[\s\n])/i,/^(?:[^\s\n]*)/i,/^(?:gantt\b)/i,/^(?:dateFormat\s[^#\n;]+)/i,/^(?:inclusiveEndDates\b)/i,/^(?:topAxis\b)/i,/^(?:axisFormat\s[^#\n;]+)/i,/^(?:tickInterval\s[^#\n;]+)/i,/^(?:includes\s[^#\n;]+)/i,/^(?:excludes\s[^#\n;]+)/i,/^(?:todayMarker\s[^\n;]+)/i,/^(?:weekday\s+monday\b)/i,/^(?:weekday\s+tuesday\b)/i,/^(?:weekday\s+wednesday\b)/i,/^(?:weekday\s+thursday\b)/i,/^(?:weekday\s+friday\b)/i,/^(?:weekday\s+saturday\b)/i,/^(?:weekday\s+sunday\b)/i,/^(?:weekend\s+friday\b)/i,/^(?:weekend\s+saturday\b)/i,/^(?:\d\d\d\d-\d\d-\d\d\b)/i,/^(?:title\s[^\n]+)/i,/^(?:accDescription\s[^#\n;]+)/i,/^(?:section\s[^\n]+)/i,/^(?:[^:\n]+)/i,/^(?::[^#\n;]+)/i,/^(?::)/i,/^(?:$)/i,/^(?:.)/i],conditions:{acc_descr_multiline:{rules:[6,7],inclusive:!1},acc_descr:{rules:[4],inclusive:!1},acc_title:{rules:[2],inclusive:!1},callbackargs:{rules:[21,22],inclusive:!1},callbackname:{rules:[18,19,20],inclusive:!1},href:{rules:[15,16],inclusive:!1},click:{rules:[24,25],inclusive:!1},INITIAL:{rules:[0,1,3,5,8,9,10,11,12,13,14,17,23,26,27,28,29,30,31,32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,52],inclusive:!0}}};return y})();k.lexer=w;function T(){this.yy={}}return c(T,"Parser"),T.prototype=k,k.Parser=T,new T})();_t.parser=_t;var Re=_t;M.extend(Te);M.extend(xe);M.extend(be);var Xt={friday:5,saturday:6},z="",St="",It=void 0,At="",tt=[],et=[],Ft=new Map,Lt=[],vt=[],st="",Mt="",Jt=["active","done","crit","milestone","vert"],Ot=[],Q="",ft=!1,Vt=!1,Rt="sunday",pt="saturday",Ct=0,We=c(function(){Lt=[],vt=[],st="",Ot=[],yt=0,Et=void 0,gt=void 0,A=[],z="",St="",Mt="",It=void 0,At="",tt=[],et=[],ft=!1,Vt=!1,Ct=0,Ft=new Map,Q="",me(),Rt="sunday",pt="saturday"},"clear"),Pe=c(function(t){Q=t},"setDiagramId"),Ne=c(function(t){St=t},"setAxisFormat"),Ye=c(function(){return St},"getAxisFormat"),Be=c(function(t){It=t},"setTickInterval"),ze=c(function(){return It},"getTickInterval"),qe=c(function(t){At=t},"setTodayMarker"),je=c(function(){return At},"getTodayMarker"),Ue=c(function(t){z=t},"setDateFormat"),Ge=c(function(){ft=!0},"enableInclusiveEndDates"),Xe=c(function(){return ft},"endDatesAreInclusive"),He=c(function(){Vt=!0},"enableTopAxis"),Ke=c(function(){return Vt},"topAxisEnabled"),Je=c(function(t){Mt=t},"setDisplayMode"),Qe=c(function(){return Mt},"getDisplayMode"),Ze=c(function(){return z},"getDateFormat"),Qt=c((t,e)=>{const i=e.toLowerCase().split(/[\s,]+/).filter(a=>a!=="");return[...new Set([...t,...i])]},"mergeTokens"),$e=c(function(t){tt=Qt(tt,t)},"setIncludes"),ts=c(function(){return tt},"getIncludes"),es=c(function(t){et=Qt(et,t)},"setExcludes"),ss=c(function(){return et},"getExcludes"),is=c(function(){return Ft},"getLinks"),as=c(function(t){st=t,Lt.push(t)},"addSection"),rs=c(function(){return Lt},"getSections"),ns=c(function(){let t=Ht();const e=10;let i=0;for(;!t&&i<e;)t=Ht(),i++;return vt=A,vt},"getTasks"),Zt=c(function(t,e,i,a){const r=t.format(e.trim()),h=t.format("YYYY-MM-DD");return a.includes(r)||a.includes(h)?!1:i.includes("weekends")&&(t.isoWeekday()===Xt[pt]||t.isoWeekday()===Xt[pt]+1)||i.includes(t.format("dddd").toLowerCase())?!0:i.includes(r)||i.includes(h)},"isInvalidDate"),os=c(function(t){Rt=t},"setWeekday"),cs=c(function(){return Rt},"getWeekday"),ls=c(function(t){pt=t},"setWeekend"),$t=c(function(t,e,i,a){if(!i.length||t.manualEndTime)return;let r;t.startTime instanceof Date?r=M(t.startTime):r=M(t.startTime,e,!0),r=r.add(1,"d");let h;t.endTime instanceof Date?h=M(t.endTime):h=M(t.endTime,e,!0);const[m,C]=ds(r,h,e,i,a);t.endTime=m.toDate(),t.renderEndTime=C},"checkTaskDates"),ds=c(function(t,e,i,a,r){let h=!1,m=null;const C=e.add(1e4,"d");for(;t<=e;){if(h||(m=e.toDate()),h=Zt(t,i,a,r),h&&(e=e.add(1,"d"),e>C))throw new Error("Failed to find a valid date that was not excluded by `excludes` after 10,000 iterations.");t=t.add(1,"d")}return[e,m]},"fixTaskDates"),te=c(function(t,e){G.warn(`Gantt: the "${t}" statement references unknown task id(s): ${e.join(", ")}. Make sure the referenced tasks exist and declare an id. Milestones need both an id and a duration, e.g. "Milestone :milestone, m1, 2023-01-01, 0d".`)},"warnAboutUnknownTaskIds"),Dt=c(function(t,e,i){if(i=i.trim(),c(C=>{const O=C.trim();return O==="x"||O==="X"},"isTimestampFormat")(e)&&/^\d+$/.test(i))return new Date(Number(i));const h=/^after\s+(?<ids>[\d\w- ]+)/.exec(i);if(h!==null){let C=null;const O=[],q=h.groups.ids.split(" ").filter(V=>V!=="");for(const V of q){const F=H(V);if(F===void 0){O.push(V);continue}(!C||F.endTime>C.endTime)&&(C=F)}if(O.length>0&&te("after",O),C)return C.endTime;const I=new Date;return I.setHours(0,0,0,0),I}let m=M(i,e.trim(),!0);if(m.isValid())return m.toDate();{G.debug("Invalid date:"+i),G.debug("With date format:"+e.trim());const C=new Date(i);if(C===void 0||isNaN(C.getTime())||C.getFullYear()<-1e4||C.getFullYear()>1e4)throw new Error("Invalid date:"+i);return C}},"getStartDate"),ee=c(function(t){const e=/^(\d+(?:\.\d+)?)([Mdhmswy]|ms)$/.exec(t.trim());return e!==null?[Number.parseFloat(e[1]),e[2]]:[NaN,"ms"]},"parseDuration"),se=c(function(t,e,i,a=!1){i=i.trim();const h=/^until\s+(?<ids>[\d\w- ]+)/.exec(i);if(h!==null){let I=null;const V=[],F=h.groups.ids.split(" ").filter(P=>P!=="");for(const P of F){const R=H(P);if(R===void 0){V.push(P);continue}(!I||R.startTime<I.startTime)&&(I=R)}if(V.length>0&&te("until",V),I)return I.startTime;const B=new Date;return B.setHours(0,0,0,0),B}let m=M(i,e.trim(),!0);if(m.isValid())return a&&(m=m.add(1,"d")),m.toDate();let C=M(t);const[O,q]=ee(i);if(Number.isNaN(O))G.warn(`Gantt: "${i}" is neither a valid date for the "${e.trim()}" date format nor a valid duration (e.g. "3d"), so it is ignored and the task gets a zero duration. Milestones need a duration too, e.g. "Milestone :milestone, m1, 2023-01-01, 0d".`);else{const I=C.add(O,q);I.isValid()&&(C=I)}return C.toDate()},"getEndDate"),yt=0,$=c(function(t){return t===void 0?(yt=yt+1,"task"+yt):t},"parseId"),us=c(function(t,e){let i;e.substr(0,1)===":"?i=e.substr(1,e.length):i=e;const a=i.split(","),r={};Wt(a,r,Jt);for(let m=0;m<a.length;m++)a[m]=a[m].trim();let h="";switch(a.length){case 1:r.id=$(),r.startTime=t.endTime,h=a[0];break;case 2:r.id=$(),r.startTime=Dt(void 0,z,a[0]),h=a[1];break;case 3:r.id=$(a[0]),r.startTime=Dt(void 0,z,a[1]),h=a[2];break}return h&&(r.endTime=se(r.startTime,z,h,ft),r.manualEndTime=M(h,"YYYY-MM-DD",!0).isValid(),$t(r,z,et,tt)),r},"compileData"),fs=c(function(t,e){let i;e.substr(0,1)===":"?i=e.substr(1,e.length):i=e;const a=i.split(","),r={};Wt(a,r,Jt);for(let h=0;h<a.length;h++)a[h]=a[h].trim();switch(a.length){case 1:r.id=$(),r.startTime={type:"prevTaskEnd",id:t},r.endTime={data:a[0]};break;case 2:r.id=$(),r.startTime={type:"getStartDate",startData:a[0]},r.endTime={data:a[1]};break;case 3:r.id=$(a[0]),r.startTime={type:"getStartDate",startData:a[1]},r.endTime={data:a[2]};break}return r},"parseData"),Et,gt,A=[],ie={},hs=c(function(t,e){const i={section:st,type:st,processed:!1,manualEndTime:!1,renderEndTime:null,raw:{data:e},task:t,classes:[]},a=fs(gt,e);i.raw.startTime=a.startTime,i.raw.endTime=a.endTime,i.id=a.id,i.prevTaskId=gt,i.active=a.active,i.done=a.done,i.crit=a.crit,i.milestone=a.milestone,i.vert=a.vert,i.vert?i.order=-1:(i.order=Ct,Ct++);const r=A.push(i);gt=i.id,ie[i.id]=r-1},"addTask"),H=c(function(t){const e=ie[t];return A[e]},"findTaskById"),ks=c(function(t,e){const i={section:st,type:st,description:t,task:t,classes:[]},a=us(Et,e);i.startTime=a.startTime,i.endTime=a.endTime,i.id=a.id,i.active=a.active,i.done=a.done,i.crit=a.crit,i.milestone=a.milestone,i.vert=a.vert,Et=i,vt.push(i)},"addTaskOrg"),Ht=c(function(){const t=c(function(i){const a=A[i];let r="";switch(A[i].raw.startTime.type){case"prevTaskEnd":{const h=H(a.prevTaskId);a.startTime=h.endTime;break}case"getStartDate":r=Dt(void 0,z,A[i].raw.startTime.startData),r&&(A[i].startTime=r);break}return A[i].startTime&&(A[i].endTime=se(A[i].startTime,z,A[i].raw.endTime.data,ft),A[i].endTime&&(A[i].processed=!0,A[i].manualEndTime=M(A[i].raw.endTime.data,"YYYY-MM-DD",!0).isValid(),$t(A[i],z,et,tt))),A[i].processed},"compileTask");let e=!0;for(const[i,a]of A.entries())t(i),e=e&&a.processed;return e},"compileTasks"),ms=c(function(t,e){let i=e;Z().securityLevel!=="loose"&&(i=ge.sanitizeUrl(e)),t.split(",").forEach(function(a){H(a)!==void 0&&(re(a,()=>{window.open(i,"_self")}),Ft.set(a,i))}),ae(t,"clickable")},"setLink"),ae=c(function(t,e){t.split(",").forEach(function(i){let a=H(i);a!==void 0&&a.classes.push(e)})},"setClass"),ys=c(function(t,e,i){if(Z().securityLevel!=="loose"||e===void 0)return;let a=[];if(typeof i=="string"){a=i.split(/,(?=(?:(?:[^"]*"){2})*[^"]*$)/);for(let h=0;h<a.length;h++){let m=a[h].trim();m.startsWith('"')&&m.endsWith('"')&&(m=m.substr(1,m.length-2)),a[h]=m}}a.length===0&&a.push(t),H(t)!==void 0&&re(t,()=>{ye.runFunc(e,...a)})},"setClickFun"),re=c(function(t,e){Ot.push(function(){const i=Q?`${Q}-${t}`:t,a=document.querySelector(`[id="${i}"]`);a!==null&&a.addEventListener("click",function(){e()})},function(){const i=Q?`${Q}-${t}`:t,a=document.querySelector(`[id="${i}-text"]`);a!==null&&a.addEventListener("click",function(){e()})})},"pushFun"),gs=c(function(t,e,i){t.split(",").forEach(function(a){ys(a,e,i)}),ae(t,"clickable")},"setClickEvent"),vs=c(function(t){Ot.forEach(function(e){e(t)})},"bindFunctions"),ps={getConfig:c(()=>Z().gantt,"getConfig"),clear:We,setDateFormat:Ue,getDateFormat:Ze,enableInclusiveEndDates:Ge,endDatesAreInclusive:Xe,enableTopAxis:He,topAxisEnabled:Ke,setAxisFormat:Ne,getAxisFormat:Ye,setTickInterval:Be,getTickInterval:ze,setTodayMarker:qe,getTodayMarker:je,setAccTitle:fe,getAccTitle:ue,setDiagramTitle:de,getDiagramTitle:le,setDiagramId:Pe,setDisplayMode:Je,getDisplayMode:Qe,setAccDescription:ce,getAccDescription:oe,addSection:as,getSections:rs,getTasks:ns,addTask:hs,findTaskById:H,addTaskOrg:ks,setIncludes:$e,getIncludes:ts,setExcludes:es,getExcludes:ss,setClickEvent:gs,setLink:ms,getLinks:is,bindFunctions:vs,parseDuration:ee,isInvalidDate:Zt,setWeekday:os,getWeekday:cs,setWeekend:ls};function Wt(t,e,i){let a=!0;for(;a;)a=!1,i.forEach(function(r){const h="^\\s*"+r+"\\s*$",m=new RegExp(h);t[0].match(m)&&(e[r]=!0,t.shift(1),a=!0)})}c(Wt,"getTaskTags");M.extend(we);var Ts=c(function(){G.debug("Something is calling, setConf, remove the call")},"setConf"),Kt={monday:Ve,tuesday:Oe,wednesday:Me,thursday:Le,friday:Fe,saturday:Ae,sunday:Ie},xs=c((t,e)=>{let i=[...t].map(()=>-1/0),a=[...t].sort((h,m)=>h.startTime-m.startTime||h.order-m.order),r=0;for(const h of a)for(let m=0;m<i.length;m++)if(h.startTime>=i[m]){i[m]=h.endTime,h.order=m+e,m>r&&(r=m);break}return r},"getMaxIntersections"),U,wt=1e4,bs=c(function(t,e,i,a){const r=Z().gantt;a.db.setDiagramId(e);const h=Z().securityLevel;let m;h==="sandbox"&&(m=mt("#i"+e));const C=h==="sandbox"?mt(m.nodes()[0].contentDocument.body):mt("body"),O=h==="sandbox"?m.nodes()[0].contentDocument:document,q=O.getElementById(e);U=q.parentElement.offsetWidth,U===void 0&&(U=1200),r.useWidth!==void 0&&(U=r.useWidth);const I=a.db.getTasks(),V=I.filter(k=>!k.vert);let F=[];for(const k of V)F.push(k.type);F=dt(F);const B={};let P=2*r.topPadding;if(a.db.getDisplayMode()==="compact"||r.displayMode==="compact"){const k={};for(const T of V)k[T.section]===void 0?k[T.section]=[T]:k[T.section].push(T);let w=0;for(const T of Object.keys(k)){const y=xs(k[T],w)+1;w+=y,P+=y*(r.barHeight+r.barGap),B[T]=y}}else{P+=V.length*(r.barHeight+r.barGap);for(const k of F)B[k]=V.filter(w=>w.type===k).length}q.setAttribute("viewBox","0 0 "+U+" "+P);const R=C.select(`[id="${e}"]`),_=_e().domain([Ce(I,function(k){return k.startTime}),De(I,function(k){return k.endTime})]).rangeRound([0,U-r.leftPadding-r.rightPadding]);function it(k,w){const T=k.startTime,y=w.startTime;let n=0;return T>y?n=1:T<y&&(n=-1),n}c(it,"taskCompare"),I.sort(it),at(I,U,P),he(R,P,U,r.useMaxWidth),R.append("text").text(a.db.getDiagramTitle()).attr("x",U/2).attr("y",r.titleTopMargin).attr("class","titleText");function at(k,w,T){const y=r.barHeight,n=y+r.barGap,u=r.topPadding,f=r.leftPadding,d=Ee().domain([0,F.length]).range(["#00B9FA","#F95002"]).interpolate(Se);nt(n,u,f,w,T,k,a.db.getExcludes(),a.db.getIncludes()),ot(f,u,w,T),rt(k,n,u,f,y,d,w),ct(n,u),lt(f,u,w,T)}c(at,"makeGantt");function rt(k,w,T,y,n,u,f){k.sort((o,g)=>o.vert===g.vert?0:o.vert?1:-1);const d=k.filter(o=>!o.vert),s=[...new Set(d.map(o=>o.order))].map(o=>d.find(g=>g.order===o));R.append("g").selectAll("rect").data(s).enter().append("rect").attr("x",0).attr("y",function(o,g){return g=o.order,g*w+T-2}).attr("width",function(){return f-r.rightPadding/2}).attr("height",w).attr("class",function(o){for(const[g,v]of F.entries())if(o.type===v)return"section section"+g%r.numberSectionStyles;return"section section0"}).enter();const x=R.append("g").selectAll("rect").data(k).enter(),l=a.db.getLinks();if(x.append("rect").attr("id",function(o){return e+"-"+o.id}).attr("rx",3).attr("ry",3).attr("x",function(o){return o.milestone?_(o.startTime)+y+.5*(_(o.endTime)-_(o.startTime))-.5*n:_(o.startTime)+y}).attr("y",function(o,g){return g=o.order,o.vert?r.gridLineStartPadding:g*w+T}).attr("width",function(o){return o.milestone?n:o.vert?.08*n:_(o.renderEndTime||o.endTime)-_(o.startTime)}).attr("height",function(o){return o.vert?d.length*(r.barHeight+r.barGap)+r.barHeight*2:n}).attr("transform-origin",function(o,g){return g=o.order,(_(o.startTime)+y+.5*(_(o.endTime)-_(o.startTime))).toString()+"px "+(g*w+T+.5*n).toString()+"px"}).attr("class",function(o){const g="task";let v="";o.classes.length>0&&(v=o.classes.join(" "));let D=0;for(const[S,E]of F.entries())o.type===E&&(D=S%r.numberSectionStyles);let p="";return o.active?o.crit?p+=" activeCrit":p=" active":o.done?o.crit?p=" doneCrit":p=" done":o.crit&&(p+=" crit"),p.length===0&&(p=" task"),o.milestone&&(p=" milestone "+p),o.vert&&(p=" vert "+p),p+=D,p+=" "+v,g+p}),x.append("text").attr("id",function(o){return e+"-"+o.id+"-text"}).text(function(o){return o.task}).attr("font-size",r.fontSize).attr("x",function(o){let g=_(o.startTime),v=_(o.renderEndTime||o.endTime);if(o.milestone&&(g+=.5*(_(o.endTime)-_(o.startTime))-.5*n,v=g+n),o.vert)return _(o.startTime)+y;const D=this.getBBox().width;return D>v-g?v+D+1.5*r.leftPadding>f?g+y-5:v+y+5:(v-g)/2+g+y}).attr("y",function(o,g){return o.vert?r.gridLineStartPadding+d.length*(r.barHeight+r.barGap)+60:(g=o.order,g*w+r.barHeight/2+(r.fontSize/2-2)+T)}).attr("text-height",n).attr("class",function(o){const g=_(o.startTime);let v=_(o.endTime);o.milestone&&(v=g+n);const D=this.getBBox().width;let p="";o.classes.length>0&&(p=o.classes.join(" "));let S=0;for(const[ut,Tt]of F.entries())o.type===Tt&&(S=ut%r.numberSectionStyles);let E="";return o.active&&(o.crit?E="activeCritText"+S:E="activeText"+S),o.done?o.crit?E=E+" doneCritText"+S:E=E+" doneText"+S:o.crit&&(E=E+" critText"+S),o.milestone&&(E+=" milestoneText"),o.vert&&(E+=" vertText"),D>v-g?v+D+1.5*r.leftPadding>f?p+" taskTextOutsideLeft taskTextOutside"+S+" "+E:p+" taskTextOutsideRight taskTextOutside"+S+" "+E+" width-"+D:p+" taskText taskText"+S+" "+E+" width-"+D}),Z().securityLevel==="sandbox"){let o;o=mt("#i"+e);const g=o.nodes()[0].contentDocument;x.filter(function(v){return l.has(v.id)}).each(function(v){var D=g.querySelector("#"+CSS.escape(e+"-"+v.id)),p=g.querySelector("#"+CSS.escape(e+"-"+v.id+"-text"));const S=D.parentNode;var E=g.createElement("a");E.setAttribute("xlink:href",l.get(v.id)),E.setAttribute("target","_top"),S.appendChild(E),E.appendChild(D),E.appendChild(p)})}}c(rt,"drawRects");function nt(k,w,T,y,n,u,f,d){if(f.length===0&&d.length===0)return;let b,s;for(const{startTime:v,endTime:D}of u)(b===void 0||v<b)&&(b=v),(s===void 0||D>s)&&(s=D);if(!b||!s)return;if(M(s).diff(M(b),"year")>5){G.warn("The difference between the min and max time is more than 5 years. This will cause performance issues. Skipping drawing exclude days.");return}const x=a.db.getDateFormat(),l=[];let L=null,o=M(b);for(;o.valueOf()<=s;)a.db.isInvalidDate(o,x,f,d)?L?L.end=o:L={start:o,end:o}:L&&(l.push(L),L=null),o=o.add(1,"d");R.append("g").selectAll("rect").data(l).enter().append("rect").attr("id",v=>e+"-exclude-"+v.start.format("YYYY-MM-DD")).attr("x",v=>_(v.start.startOf("day"))+T).attr("y",r.gridLineStartPadding).attr("width",v=>_(v.end.endOf("day"))-_(v.start.startOf("day"))).attr("height",n-w-r.gridLineStartPadding).attr("transform-origin",function(v,D){return(_(v.start)+T+.5*(_(v.end)-_(v.start))).toString()+"px "+(D*k+.5*n).toString()+"px"}).attr("class","exclude-range")}c(nt,"drawExcludeDays");function K(k,w,T,y){if(T<=0||k>w)return 1/0;const n=w-k,u=M.duration({[y??"day"]:T}).asMilliseconds();return u<=0?1/0:Math.ceil(n/u)}c(K,"getEstimatedTickCount");function ot(k,w,T,y){const n=a.db.getDateFormat(),u=a.db.getAxisFormat();let f;u?f=u:n==="D"?f="%d":f=r.axisFormat??"%Y-%m-%d";let d=ve(_).tickSize(-y+w+r.gridLineStartPadding).tickFormat(Yt(f));const s=/^([1-9]\d*)(millisecond|second|minute|hour|day|week|month)$/.exec(a.db.getTickInterval()||r.tickInterval);if(s!==null){const x=parseInt(s[1],10);if(isNaN(x)||x<=0)G.warn(`Invalid tick interval value: "${s[1]}". Skipping custom tick interval.`);else{const l=s[2],L=a.db.getWeekday()||r.weekday,o=_.domain(),g=o[0],v=o[1],D=K(g,v,x,l);if(D>wt)G.warn(`The tick interval "${x}${l}" would generate ${D} ticks, which exceeds the maximum allowed (${wt}). This may indicate an invalid date or time range. Skipping custom tick interval.`);else switch(l){case"millisecond":d.ticks(Gt.every(x));break;case"second":d.ticks(Ut.every(x));break;case"minute":d.ticks(jt.every(x));break;case"hour":d.ticks(qt.every(x));break;case"day":d.ticks(zt.every(x));break;case"week":d.ticks(Kt[L].every(x));break;case"month":d.ticks(Bt.every(x));break}}}if(R.append("g").attr("class","grid").attr("transform","translate("+k+", "+(y-50)+")").call(d).selectAll("text").style("text-anchor","middle").attr("fill","#000").attr("stroke","none").attr("font-size",10).attr("dy","1em"),a.db.topAxisEnabled()||r.topAxis){let x=pe(_).tickSize(-y+w+r.gridLineStartPadding).tickFormat(Yt(f));if(s!==null){const l=parseInt(s[1],10);if(isNaN(l)||l<=0)G.warn(`Invalid tick interval value: "${s[1]}". Skipping custom tick interval.`);else{const L=s[2],o=a.db.getWeekday()||r.weekday,g=_.domain(),v=g[0],D=g[1];if(K(v,D,l,L)<=wt)switch(L){case"millisecond":x.ticks(Gt.every(l));break;case"second":x.ticks(Ut.every(l));break;case"minute":x.ticks(jt.every(l));break;case"hour":x.ticks(qt.every(l));break;case"day":x.ticks(zt.every(l));break;case"week":x.ticks(Kt[o].every(l));break;case"month":x.ticks(Bt.every(l));break}}}R.append("g").attr("class","grid").attr("transform","translate("+k+", "+w+")").call(x).selectAll("text").style("text-anchor","middle").attr("fill","#000").attr("stroke","none").attr("font-size",10)}}c(ot,"makeGrid");function ct(k,w){let T=0;const y=Object.keys(B).map(n=>[n,B[n]]);R.append("g").selectAll("text").data(y).enter().append(function(n){const u=n[0].split(ke.lineBreakRegex),f=-(u.length-1)/2,d=O.createElementNS("http://www.w3.org/2000/svg","text");d.setAttribute("dy",f+"em");for(const[b,s]of u.entries()){const x=O.createElementNS("http://www.w3.org/2000/svg","tspan");x.setAttribute("alignment-baseline","central"),x.setAttribute("x","10"),b>0&&x.setAttribute("dy","1em"),x.textContent=s,d.appendChild(x)}return d}).attr("x",10).attr("y",function(n,u){if(u>0)for(let f=0;f<u;f++)return T+=y[u-1][1],n[1]*k/2+T*k+w;else return n[1]*k/2+w}).attr("font-size",r.sectionFontSize).attr("class",function(n){for(const[u,f]of F.entries())if(n[0]===f)return"sectionTitle sectionTitle"+u%r.numberSectionStyles;return"sectionTitle"})}c(ct,"vertLabels");function lt(k,w,T,y){const n=a.db.getTodayMarker();if(n==="off")return;const u=R.append("g").attr("class","today"),f=new Date,d=u.append("line");d.attr("x1",_(f)+k).attr("x2",_(f)+k).attr("y1",r.titleTopMargin).attr("y2",y-r.titleTopMargin).attr("class","today"),n!==""&&d.attr("style",n.replace(/,/g,";"))}c(lt,"drawToday");function dt(k){const w={},T=[];for(let y=0,n=k.length;y<n;++y)Object.prototype.hasOwnProperty.call(w,k[y])||(w[k[y]]=!0,T.push(k[y]));return T}c(dt,"checkUnique")},"draw"),ws={setConf:Ts,draw:bs},_s=c(t=>`
  .mermaid-main-font {
        font-family: ${t.fontFamily};
  }

  .exclude-range {
    fill: ${t.excludeBkgColor};
  }

  .section {
    stroke: none;
    opacity: 0.2;
  }

  .section0 {
    fill: ${t.sectionBkgColor};
  }

  .section2 {
    fill: ${t.sectionBkgColor2};
  }

  .section1,
  .section3 {
    fill: ${t.altSectionBkgColor};
    opacity: 0.2;
  }

  .sectionTitle0 {
    fill: ${t.titleColor};
  }

  .sectionTitle1 {
    fill: ${t.titleColor};
  }

  .sectionTitle2 {
    fill: ${t.titleColor};
  }

  .sectionTitle3 {
    fill: ${t.titleColor};
  }

  .sectionTitle {
    text-anchor: start;
    font-family: ${t.fontFamily};
  }


  /* Grid and axis */

  .grid .tick {
    stroke: ${t.gridColor};
    opacity: 0.8;
    shape-rendering: crispEdges;
  }

  .grid .tick text {
    font-family: ${t.fontFamily};
    fill: ${t.textColor};
  }

  .grid path {
    stroke-width: 0;
  }


  /* Today line */

  .today {
    fill: none;
    stroke: ${t.todayLineColor};
    stroke-width: 2px;
  }


  /* Task styling */

  /* Default task */

  .task {
    stroke-width: 2;
  }

  .taskText {
    text-anchor: middle;
    font-family: ${t.fontFamily};
  }

  .taskTextOutsideRight {
    fill: ${t.taskTextDarkColor};
    text-anchor: start;
    font-family: ${t.fontFamily};
  }

  .taskTextOutsideLeft {
    fill: ${t.taskTextDarkColor};
    text-anchor: end;
  }


  /* Special case clickable */

  .task.clickable {
    cursor: pointer;
  }

  .taskText.clickable {
    cursor: pointer;
    fill: ${t.taskTextClickableColor} !important;
    font-weight: bold;
  }

  .taskTextOutsideLeft.clickable {
    cursor: pointer;
    fill: ${t.taskTextClickableColor} !important;
    font-weight: bold;
  }

  .taskTextOutsideRight.clickable {
    cursor: pointer;
    fill: ${t.taskTextClickableColor} !important;
    font-weight: bold;
  }


  /* Specific task settings for the sections*/

  .taskText0,
  .taskText1,
  .taskText2,
  .taskText3 {
    fill: ${t.taskTextColor};
  }

  .task0,
  .task1,
  .task2,
  .task3 {
    fill: ${t.taskBkgColor};
    stroke: ${t.taskBorderColor};
  }

  .taskTextOutside0,
  .taskTextOutside2
  {
    fill: ${t.taskTextOutsideColor};
  }

  .taskTextOutside1,
  .taskTextOutside3 {
    fill: ${t.taskTextOutsideColor};
  }


  /* Active task */

  .active0,
  .active1,
  .active2,
  .active3 {
    fill: ${t.activeTaskBkgColor};
    stroke: ${t.activeTaskBorderColor};
  }

  .activeText0,
  .activeText1,
  .activeText2,
  .activeText3 {
    fill: ${t.taskTextDarkColor} !important;
  }


  /* Completed task */

  .done0,
  .done1,
  .done2,
  .done3 {
    stroke: ${t.doneTaskBorderColor};
    fill: ${t.doneTaskBkgColor};
    stroke-width: 2;
  }

  .doneText0,
  .doneText1,
  .doneText2,
  .doneText3 {
    fill: ${t.taskTextDarkColor} !important;
  }

  /* Done task text displayed outside the bar sits against the diagram background,
     not against the done-task bar, so it must use the outside/contrast color. */
  .doneText0.taskTextOutsideLeft,
  .doneText0.taskTextOutsideRight,
  .doneText1.taskTextOutsideLeft,
  .doneText1.taskTextOutsideRight,
  .doneText2.taskTextOutsideLeft,
  .doneText2.taskTextOutsideRight,
  .doneText3.taskTextOutsideLeft,
  .doneText3.taskTextOutsideRight {
    fill: ${t.taskTextOutsideColor} !important;
  }


  /* Tasks on the critical line */

  .crit0,
  .crit1,
  .crit2,
  .crit3 {
    stroke: ${t.critBorderColor};
    fill: ${t.critBkgColor};
    stroke-width: 2;
  }

  .activeCrit0,
  .activeCrit1,
  .activeCrit2,
  .activeCrit3 {
    stroke: ${t.critBorderColor};
    fill: ${t.activeTaskBkgColor};
    stroke-width: 2;
  }

  .doneCrit0,
  .doneCrit1,
  .doneCrit2,
  .doneCrit3 {
    stroke: ${t.critBorderColor};
    fill: ${t.doneTaskBkgColor};
    stroke-width: 2;
    cursor: pointer;
    shape-rendering: crispEdges;
  }

  .milestone {
    transform: rotate(45deg) scale(0.8,0.8);
  }

  .milestoneText {
    font-style: italic;
  }
  .doneCritText0,
  .doneCritText1,
  .doneCritText2,
  .doneCritText3 {
    fill: ${t.taskTextDarkColor} !important;
  }

  /* Done-crit task text outside the bar — same reasoning as doneText above. */
  .doneCritText0.taskTextOutsideLeft,
  .doneCritText0.taskTextOutsideRight,
  .doneCritText1.taskTextOutsideLeft,
  .doneCritText1.taskTextOutsideRight,
  .doneCritText2.taskTextOutsideLeft,
  .doneCritText2.taskTextOutsideRight,
  .doneCritText3.taskTextOutsideLeft,
  .doneCritText3.taskTextOutsideRight {
    fill: ${t.taskTextOutsideColor} !important;
  }

  .vert {
    stroke: ${t.vertLineColor};
  }

  .vertText {
    font-size: 15px;
    text-anchor: middle;
    fill: ${t.vertLineColor} !important;
  }

  .activeCritText0,
  .activeCritText1,
  .activeCritText2,
  .activeCritText3 {
    fill: ${t.taskTextDarkColor} !important;
  }

  .titleText {
    text-anchor: middle;
    font-size: 18px;
    fill: ${t.titleColor||t.textColor};
    font-family: ${t.fontFamily};
  }
`,"getStyles"),Cs=_s,Ls={parser:Re,db:ps,renderer:ws,styles:Cs};export{Ls as diagram};
