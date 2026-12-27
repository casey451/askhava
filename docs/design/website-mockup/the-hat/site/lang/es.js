(window.LAFTLY_LANG=window.LAFTLY_LANG||{}).es={
now:'Ahora en español.',film:'a/film-es.mp4',
at:c=>(/^1:/.test(c)?'la ':'las ')+c,
when:(c,d)=>(/^1:/.test(c)?'la ':'las ')+c+(d?' del '+d:' de hoy'),
letters:/[ñ¿¡]/,
strong:new Set('necesito necesita necesitamos quiero queremos quisiera busco pintar pintor pintura arreglar arreglo reparar reparación instalar cambiar limpiar limpieza fuga gotera gotea goteando plomero plomería electricista jardinero cotización cotizaciones cuarto cocina baño sala techo piso puerta ventana tubería inodoro lavabo calentador aire acondicionado enfría funciona sirve descompuesto roto rota tengo hay ayuda por favor mudanza cerca cortar pasto césped árbol luz luces enchufe apagador'.split(' ').filter(w=>!'cerca aire favor por sala'.split(' ').includes(w))),
common:new Set('el la los las un una unos unas de del que en mi mis se está están es no para por con y al lo le su casa cerca aire favor sala agua nuevo nueva antes porque muy'.split(' ').filter(w=>w!=='no')),
jobs:[/fuga|gote|plomer|tuber|inodoro|lavabo|calentador de agua|desag/i,/aire|clima|calefac/i,/\bluz|luces|el[eé]ctric|enchufe|apagador/i,/pint/i,/limp/i,/jard|pasto|c[eé]sped|[aá]rbol|seto|patio/i,/garaje|cochera/i,/arregl|puerta|port[oó]n|repis|colgar/i],
text:{
'Laftly, home':'Laftly, inicio',
'Measure twice, hire once':'Mida dos veces, contrate una','Free quotes from local businesses.':'Cotizaciones gratis de negocios locales.','What do you need done? A leak, a new AC, a room to paint…':'¿Qué trabajo necesita? Una fuga, un aire nuevo, un cuarto por pintar…','What do you need done?':'¿Qué trabajo necesita?','ZIP':'ZIP','Get quotes':'Cotizar',
'Enter your ZIP to see if we’re in your area.':'Escriba su ZIP para ver si estamos en su zona.','Yes, we’re in {z}.':'Sí, estamos en {z}.','We’re not in {z} yet.':'Todavía no estamos en {z}.','We’re opening one area at a time.':'Abrimos una zona a la vez.',

'Only the business you pick gets your contact info.':'Solo el negocio que elija recibe sus datos de contacto.','You can ask again, free.':'Puede preguntar otra vez, gratis.',
'Read their reviews first. Laftly doesn’t check a business’s work, background or insurance.':'Lea antes sus reseñas. Laftly no revisa el trabajo, los antecedentes ni el seguro de un negocio.',
'Menu':'Menú',
'What we help with':'En qué ayudamos',
'About us':'Nosotros',
'More':'Más',
'The fine print':'La letra pequeña',
'In an emergency, call 911. Laftly isn’t an emergency service.':'En una emergencia, llame al 911. Laftly no es un servicio de emergencias.',
'Laftly is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly. We don’t check their work, background or insurance.':'Laftly no es contratista y no realiza, cotiza ni supervisa trabajos. Pasamos su solicitud y le mostramos cotizaciones de negocios locales independientes, tal como las escribieron. Usted elige y contrata al negocio directamente. No revisamos su trabajo, antecedentes ni seguro.',
'Laftly doesn’t judge what needs an emergency response. If your message mentions gas, smoke, fire, a CO alarm going off or a downed power line, we send one automatic reminder to call 911.':'Laftly no decide qué necesita atención de emergencia. Si su mensaje menciona gas, humo, fuego, una alarma de monóxido o un cable eléctrico caído, enviamos un recordatorio automático de llamar al 911.',
'Two wooden figures shake hands at a front door':'Dos figuras de madera se dan la mano en la puerta de una casa',
'Our mission':'Nuestra misión',
'Get free quotes':'Cotizar gratis','Tell us what you need done first.':'Primero díganos qué necesita.','Add your 5-digit ZIP.':'Agregue su código postal de 5 dígitos.',
'Look inside':'Mire adentro','Tap a room to start that job.':'Toque un cuarto para empezar ese trabajo.','Play the film':'Ver el video','Pause the film':'Pausar el video','Turn sound on':'Activar el sonido','Turn sound off':'Quitar el sonido',

'What can we help with?':'¿En qué le ayudamos?','Tap one to start. We know who to ask.':'Toque uno para empezar. Sabemos a quién preguntar.',
'Plumbing':'Plomería','AC and heating':'Aire y calefacción','Electrical':'Electricidad','Painting':'Pintura','Cleaning':'Limpieza','Yard care':'Jardinería','Garage doors':'Puertas de garaje','Handyman':'Arreglos varios','Something else':'Otra cosa','Moving, patio pavers, holiday lights, and more.':'Mudanzas, adoquines, luces navideñas y más.',
'A leak that needs fixing':'Una fuga que hay que arreglar','The AC blows warm air':'El aire sopla caliente','Some lights won’t come on':'Unas luces no prenden','A room to paint':'Un cuarto por pintar','The house needs a deep clean':'La casa necesita una limpieza a fondo','The yard needs a cleanup':'El jardín necesita una limpieza','The garage door won’t open':'La puerta del garaje no abre','The gate won’t stay shut':'El portón no se queda cerrado',
'How it works':'Cómo funciona','Tell us once':'Cuéntenos una vez','One sentence is enough. We do the asking around for you.':'Con una frase basta. Nosotros preguntamos por usted.','You pick':'Usted elige','Businesses have 24 hours to send a quote. Compare prices and pick the one that fits.':'Los negocios tienen 24 horas para cotizar. Compare precios y elija la que le convenga.','They say yes':'El negocio acepta','Now it’s settled. They get your contact info and reach out. You hire them directly.':'Ahora sí está hecho. Reciben sus datos y se comunican con usted. Usted los contrata directamente.',
'One half of a wooden joint, waiting':'La mitad de una unión de madera, en espera','The second half moves up beside it, with a gap':'La otra mitad se acerca, con un espacio','A small wooden handyman pushes the two halves of the Laftly logo together':'Un pequeño trabajador de madera junta las dos mitades del logo de Laftly','A sage green house with the front open like a dollhouse, showing every room, and Frankie having coffee on the steps':'Una casa verde abierta por el frente como casa de muñecas, con todos los cuartos a la vista y Frankie tomando café en los escalones','Both halves locked together':'Las dos mitades unidas',
'What a quote looks like':'Así se ve una cotización','A sample, so you know what to expect.':'Una muestra, para que sepa qué esperar.','New':'Nueva','Includes':'Incluye','Can come':'Puede ir','License':'Licencia','Number shown here':'Aquí se ve el número','Reviews':'Reseñas','Read their reviews':'Leer sus reseñas',
'Hear from one business, not ten':'Le contacta un negocio, no diez','Only the business you pick gets your contact info, once they say yes. The others never see it.':'Solo el negocio que elija recibe sus datos, cuando acepte. Los demás nunca los ven.','What a business sees':'Lo que ve un negocio','Before you pick':'Antes de elegir','Once it says yes':'Cuando acepta','Job':'Trabajo','Paint the living room':'Pintar la sala','Name':'Nombre','Address':'Dirección','Phone':'Teléfono','Hidden':'Oculto','Contact':'Contacto','Phone or email':'Teléfono o correo',
'What you get':'Lo que usted recibe','It’s free':'Es gratis','Asking is free. So is picking. You never pay Laftly.':'Preguntar es gratis. Elegir también. Nunca le paga a Laftly.','24 hours, not weeks':'24 horas, no semanas','That’s how long businesses have to send you a price.':'Es el tiempo que tienen los negocios para enviarle un precio.','See who you’re hiring':'Vea a quién contrata','Quotes link to their reviews, and show the license number when the job needs one.':'Las cotizaciones llevan a sus reseñas y muestran el número de licencia cuando el trabajo la requiere.',
'A sage green house on a quiet street':'Una casa verde en una calle tranquila','Good work starts with a good fit.':'El buen trabajo empieza cuando todo encaja.',
'Own a business?':'¿Tiene un negocio?','See how Laftly works for businesses.':'Vea cómo funciona Laftly para negocios.','For businesses':'Para negocios','Who runs Laftly':'Quién maneja Laftly',
'Laftly is run by Laftly LLC.':'Laftly es de Laftly LLC.',
'Laftly isn’t an emergency service and doesn’t judge what needs an emergency response. If your message mentions gas, smoke, fire, a CO alarm going off or a downed power line, we send one automatic reminder to call 911. Don’t rely on Laftly in an emergency: call 911.':'Laftly no es un servicio de emergencias y no decide qué es una emergencia. Si su mensaje menciona gas, humo, fuego, una alarma de monóxido de carbono o un cable eléctrico caído, enviamos un recordatorio automático para que llame al 911. No dependa de Laftly en una emergencia: llame al 911.',
'What Laftly is':'Qué es Laftly','Laftly is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly.':'Laftly no es contratista y no realiza, cotiza ni supervisa trabajos. Pasamos su solicitud a negocios locales independientes y le mostramos sus cotizaciones, tal como las escribieron. Usted elige, y contrata directamente al negocio.',
'Two quick questions':'Dos preguntas rápidas','Your request':'Su solicitud','How soon?':'¿Para cuándo?','Urgent':'Urgente','This week':'Esta semana','No rush':'Sin prisa','Pick how soon.':'Elija para cuándo.','Quotes can still take 24 hours. In an emergency, call 911.':'Las cotizaciones pueden tardar 24 horas. En una emergencia, llame al 911.','Gas or a burning smell? Smoke, fire, sparks or a shock? Get out, stay clear and call 911 first.':'¿Huele a gas o a quemado? ¿Humo, fuego, chispas o una descarga? Salga, aléjese y llame primero al 911.',
'How should we send your quotes?':'¿Cómo le enviamos sus cotizaciones?','Text me':'Por mensaje de texto','Email me':'Por correo','Add your email.':'Agregue su correo.','Your email':'Su correo','Text it to us':'Enviar por mensaje','Send my request':'Enviar mi solicitud','Your texting app will open. Press Send there. We don’t have your request until you do.':'Se abrirá su app de mensajes. Toque Enviar ahí. No tendremos su solicitud hasta que lo haga.','We’ll email you a private link to your request.':'Le enviaremos por correo un enlace privado a su solicitud.',
'Texting us is your OK to get automated texts about your own request. Message and data rates may apply. Reply STOP to stop, HELP for help. You must be 18 or older.':'Al escribirnos, acepta recibir mensajes automáticos sobre su propia solicitud. Pueden aplicarse tarifas de mensajes y datos. Responda STOP para dejar de recibirlos, AYUDA para recibir ayuda. Debe tener 18 años o más.',
'Press Send in your texting app':'Toque Enviar en su app de mensajes','Your words are already filled in. We don’t have your request until you press Send.':'Su mensaje ya está escrito. No tendremos su solicitud hasta que toque Enviar.','Send':'Enviar','Go back':'Volver','You':'Usted',
'We’ve got your request.':'Ya tenemos su solicitud.','Your request is out.':'Su solicitud ya salió.','It goes out at 8 a.m. today, when businesses are up.':'Sale hoy a las 8 a.m., cuando abren los negocios.','It goes out at 8 a.m. tomorrow, when businesses are up.':'Sale mañana a las 8 a.m., cuando abren los negocios.','We sent it to 4 local businesses at {t}':'La enviamos a 4 negocios locales a {t}','Sent':'Enviada','Goes out':'Sale','Quotes can come in until':'Pueden llegar cotizaciones hasta',
'We’ll text you when a quote comes in, and again when the 24 hours are up.':'Le escribiremos cuando llegue una cotización, y otra vez al terminar las 24 horas.','We’ll email you when a quote comes in, and again when the 24 hours are up.':'Le enviaremos un correo cuando llegue una cotización, y otra vez al terminar las 24 horas.','You can close this page.':'Puede cerrar esta página.','Frankie waiting on the porch steps with a mug':'Frankie espera en los escalones con una taza','Add a photo or detail':'Agregar una foto o un detalle','What’s next':'Lo que sigue','Quotes show up on this page.':'Las cotizaciones aparecen en esta página.','You pick the one that fits.':'Usted elige la que le convenga.','If they say yes, they get your contact info and reach out.':'Si aceptan, reciben sus datos y se comunican con usted.','Close my request':'Cerrar mi solicitud',
'You have a quote.':'Tiene una cotización.','You have {n} quotes.':'Tiene {n} cotizaciones.','More can come in until {t}.':'Pueden llegar más hasta {t}.','Shown in the order they came in. Pick the one that fits.':'En el orden en que llegaron. Elija la que le convenga.','Pick this one':'Elegir esta','Made-up quotes for this preview. The final price is between you and the business.':'Cotizaciones inventadas para esta vista previa. El precio final es entre usted y el negocio.',
'Pick {b}?':'¿Elegir a {b}?','Once they say yes, they get your contact info. No other business does.':'Cuando acepten, reciben sus datos de contacto. Ningún otro negocio los recibe.','Yes, pick them':'Sí, elegir','Not yet':'Todavía no',
'Picked. Now it’s their turn.':'Elegido. Ahora les toca a ellos.','{b} has until {t} to say yes.':'{b} tiene hasta {t} para aceptar.','We’ll text you either way.':'Le avisaremos por mensaje de todos modos.','We’ll email you either way.':'Le avisaremos por correo de todos modos.','They’ll get your contact info once they say yes.':'Recibirán sus datos de contacto cuando acepten.','Their quote':'Su cotización','Change my mind':'Cambié de opinión',
'They said yes.':'Aceptaron.','{b} has your contact info now and will reach out.':'{b} ya tiene sus datos y se comunicará con usted.','Agree on the price and the day with them. You hire them directly.':'Acuerden el precio y el día. Usted los contrata directamente.','Need something else done?':'¿Necesita algo más?','Send Laftly to a neighbor':'Enviar Laftly a un vecino',
'They didn’t answer in time.':'No respondieron a tiempo.','They can’t take this job.':'No pueden tomar este trabajo.','Your other quotes are still here.':'Sus otras cotizaciones siguen aquí.','See your other quote':'Ver su otra cotización','See your other {n} quotes':'Ver sus otras {n} cotizaciones','Ask again':'Pedir otra vez',
'No quotes this time.':'Esta vez no hubo cotizaciones.','We asked 4 local businesses and none sent one this time. A photo or the size of the job helps, and asking again is free.':'Preguntamos a 4 negocios locales y esta vez ninguno cotizó. Una foto o el tamaño del trabajo ayuda, y volver a preguntar es gratis.','Add details and ask again':'Agregar detalles y pedir otra vez','Asking again gives businesses a new 24 hours.':'Preguntar otra vez les da a los negocios otras 24 horas.','We’re growing one area at a time.':'Crecemos una zona a la vez.','Check another ZIP':'Probar otro código postal','Your request is closed.':'Su solicitud está cerrada.','All done. Come back any time.':'Listo. Vuelva cuando quiera.','Ask for something else':'Pedir otra cosa',
'Text from Laftly':'Mensaje de Laftly','Email from Laftly':'Correo de Laftly','We’ve got your request. It goes out at 8 a.m. Your private page: laftly.com/r/sample':'Ya tenemos su solicitud. Sale a las 8 a.m. Su página privada: laftly.com/r/sample','Your request is out. Your private page: laftly.com/r/sample':'Su solicitud ya salió. Su página privada: laftly.com/r/sample','You have a quote. See it on your private page.':'Tiene una cotización. Véala en su página privada.','You have new quotes. See them on your private page.':'Tiene cotizaciones nuevas. Véalas en su página privada.','No quotes came in this time. Asking again is free.':'Esta vez no llegaron cotizaciones. Volver a preguntar es gratis.','{b} said yes. They have your contact info and will reach out.':'{b} aceptó. Ya tiene sus datos y se comunicará con usted.','{b} can’t take this job.':'{b} no puede tomar este trabajo.','{b} didn’t answer in time.':'{b} no respondió a tiempo.',
'Repairs, new projects and everything in between. Tap one to start.':'Arreglos, proyectos nuevos y todo lo demás. Toque uno para empezar.',
'A sentence is plenty. We take it to local businesses that do that kind of work.':'Con una frase basta. La llevamos a negocios locales que hacen ese tipo de trabajo.',
'They have 24 hours to send you a price. Compare the quotes and pick the one you like.':'Tienen 24 horas para enviarle un precio. Compare las cotizaciones y elija la que le guste.',
'They get your contact info and reach out to plan the work. You hire and pay them directly.':'Reciben sus datos y se comunican para planear el trabajo. Usted los contrata y les paga directamente.',
'This one’s a sample. Yours will be about your job.':'Esta es una muestra. Las suyas serán sobre su trabajo.',
'Your contact info goes to the business you pick, once they say yes. The others never see it.':'Sus datos van al negocio que usted elija, cuando acepte. Los demás nunca los ven.',
'After they say yes':'Cuando aceptan',
'Why use Laftly':'Por qué usar Laftly',
'Asking, comparing and picking are all free for you.':'Preguntar, comparar y elegir es gratis para usted.',
'You’re not left waiting':'No se queda esperando',
'Businesses have 24 hours to send a price. We’ll tell you when time’s up.':'Los negocios tienen 24 horas para enviar un precio. Le avisamos cuando se acaba el tiempo.',
'Quotes link to the business’s reviews. If the job needs a license, you’ll see that number too.':'Las cotizaciones llevan a las reseñas del negocio. Si el trabajo necesita licencia, también verá el número.',
'You picked. Now it’s their turn.':'Ya eligió. Ahora les toca a ellos.',
'Quotes can still take up to 24 hours. In an emergency, call 911.':'Las cotizaciones pueden tardar hasta 24 horas. En una emergencia, llame al 911.',
'We asked 4 local businesses, and none sent a quote this time. A photo or the size of the job can help. Asking again is free.':'Preguntamos a 4 negocios locales y esta vez ninguno cotizó. Una foto o el tamaño del trabajo puede ayudar. Preguntar otra vez es gratis.',
'You never pay us':'Nunca nos paga',
'Your request is on its way.':'Su solicitud va en camino.',
'Finding help shouldn’t be a second job':'Buscar ayuda no debería ser otro trabajo',
'Calling around. Explaining the same leak again and again. Waiting to hear back. We built Laftly to take that off your hands.':'Llamar a uno y a otro. Explicar la misma fuga una y otra vez. Esperar respuesta. Creamos Laftly para quitarle esa carga.',
'Tell us once what you need done, big or small. We take it to local businesses that do that kind of work, and they have 24 hours to send you a price. You compare, and you pick.':'Díganos una vez lo que necesita, sea grande o pequeño. Lo llevamos a negocios locales que hacen ese tipo de trabajo, y tienen 24 horas para enviarle un precio. Usted compara y usted elige.',
'Good for both sides of the door':'Bueno a los dos lados de la puerta',
'For you':'Para usted',
'It’s free. You see prices before you talk to anyone, and you only hear from the business you picked.':'Es gratis. Ve los precios antes de hablar con nadie, y solo le contacta el negocio que eligió.',
'For local businesses':'Para los negocios locales',
'They hear about jobs nearby, quote the ones they want, and talk with someone who already picked them.':'Se enteran de trabajos cercanos, cotizan los que quieren y hablan con alguien que ya los eligió.',
'How we see it':'Cómo lo vemos',
'The choice is yours':'La decisión es suya',
'Quotes show up in the order they come in. We don’t push one over another.':'Las cotizaciones aparecen en el orden en que llegan. No favorecemos a ninguna.',
'A quote should be easy to read':'Una cotización debe ser fácil de leer',
'What it costs, what’s included and when they can come. All in one place.':'Cuánto cuesta, qué incluye y cuándo pueden ir. Todo en un solo lugar.',
'Then we get out of the way':'Después nos hacemos a un lado',
'Once they say yes, it’s between the two of you. You hire them and pay them directly.':'Cuando aceptan, queda entre ustedes. Usted los contrata y les paga directamente.',
'To make hiring local help as easy as asking a neighbor.':'Que contratar ayuda local sea tan fácil como preguntarle a un vecino.',
'Where the name comes from':'De dónde viene el nombre',
'{l} is a Norwegian way of building with logs. Each one is cut to fit the one beneath it, so the wall holds together. Our logo is two pieces that fit the same way.':'{l} es una forma noruega de construir con troncos. Cada uno se corta para encajar con el de abajo, y así la pared se sostiene. Nuestro logo son dos piezas que encajan igual.',
'A tradesperson with a phone and a coffee outside a neat workshop':'Un trabajador con un teléfono y un café frente a un taller ordenado',
}};
{const Q=`Find the leak, new parts, test it|Buscar la fuga, piezas nuevas y prueba
Find and repair, haul away old parts|Buscar, reparar y llevarse las piezas viejas
Repair and a check of nearby pipes|Reparar y revisar la tubería cercana
New AC, set up and tested, old one hauled away|Aire nuevo, instalado y probado, se llevan el viejo
New AC, set up and tested|Aire nuevo, instalado y probado
New AC, new thermostat, old one hauled away|Aire y termostato nuevos, se llevan el viejo
Find the fault, repair, test every light|Buscar la falla, reparar y probar cada luz
Repair and new switches if needed|Reparar y cambiar apagadores si hace falta
Find the fault and repair|Buscar la falla y reparar
One room, two coats, paint included|Un cuarto, dos manos, pintura incluida
One room, two coats, you buy the paint|Un cuarto, dos manos, usted compra la pintura
One room, two coats, small repairs, paint included|Un cuarto, dos manos, reparaciones pequeñas, pintura incluida
Whole home, inside the oven and fridge|Toda la casa, con horno y refrigerador por dentro
Whole home, bring our own supplies|Toda la casa, llevamos los productos
Whole home and inside windows|Toda la casa y ventanas por dentro
Trim, weed, haul everything away|Podar, desyerbar y llevarse todo
Trim and weed, bags left at the curb|Podar y desyerbar, bolsas en la acera
Trim, weed, haul away, new mulch|Podar, desyerbar, llevarse todo y mantillo nuevo
Repair the opener, balance the door|Reparar el motor y ajustar la puerta
New springs if needed, tune-up|Resortes nuevos si hace falta y ajuste
Repair and a full check|Reparación y revisión completa
Up to two hours, small parts included|Hasta dos horas, piezas pequeñas incluidas
Fix it, plus one more small job|Arreglarlo, más otro trabajo pequeño
Up to two hours|Hasta dos horas
Tomorrow, 8 to 10 a.m.|Mañana, de 8 a 10 a.m.
Tomorrow afternoon|Mañana por la tarde
Tomorrow, 9 to 11 a.m.|Mañana, de 9 a 11 a.m.
Tomorrow, 1 to 3 p.m.|Mañana, de 1 a 3 p.m.
In 2 days|En 2 días
In 3 days|En 3 días
Tomorrow|Mañana
Monday|Lunes
Tuesday|Martes
Thursday|Jueves
Friday|Viernes
Saturday|Sábado
Friday morning|Viernes por la mañana
Next Monday|El próximo lunes
Tuesday to Wednesday|De martes a miércoles`;for(const l of Q.split('\n')){const [a,b]=l.split('|');window.LAFTLY_LANG.es.text[a]=b}}
